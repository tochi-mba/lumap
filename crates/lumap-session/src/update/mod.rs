//! Keeping lumap current, modelled on rexplayer's updater and made show-safe: it asks GitHub
//! for the latest release once a day, downloads by default on a background worker,
//! verifies it against the published SHA-256, and installs only when the user clicks
//! "Install and restart". Nothing happens while show mode is on or an output window is open,
//! and nothing happens in the first 45 seconds after launch.
//!
//! [`flow`] holds every decision as pure functions over [`flow::UpdateSettings`], [`offer`]
//! parses releases and checks hashes, [`worker`] does the network and the files, and
//! [`Updater`] ties them to the editor.

pub mod flow;
pub mod offer;
pub mod worker;

use flow::{Banner, Moment, Stage, StartupNews, UpdateSettings};
use offer::{check_due, is_safe_installer_name, sha256_file_hex, Version};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use worker::{Event, Fetcher, Worker};

/// What the user asked from the status bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Download the available version now.
    Download,
    /// Hand the verified installer to Windows and close.
    Install,
    /// Keep quiet for a day.
    Later,
    /// Never offer this version again.
    Skip,
    /// Look now, whatever the schedule says.
    CheckNow,
}

/// State shown by the manual update controls (the worker never blocks the UI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckUi {
    /// A manual or automatic check is queued or running.
    pub checking: bool,
    /// Checking is safe right now and the worker is free.
    pub enabled: bool,
    /// Human-readable result or reason for being unavailable.
    pub detail: String,
    /// Why "Install and restart" is greyed out right now, or `None` when it may be clicked.
    pub install_refused: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CheckKind {
    Auto,
    Manual,
}

/// The updater as the editor sees it.
pub struct Updater {
    worker: Worker,
    dir: PathBuf,
    launched: Instant,
    running: Option<Version>,
    /// Set when the installer has been started: the app should close.
    pub closing: bool,
    can_install: bool,
    check_requested: bool,
    in_flight: Option<CheckKind>,
    check_feedback: Option<String>,
}

/// Whether self-installing downloaded installers is supported on this platform.
pub const fn installer_supported() -> bool {
    matches!(
        lumap_sources::live_input::os::host_platform(),
        lumap_sources::live_input::os::HostPlatform::Windows
    )
}

impl std::fmt::Debug for Updater {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Updater")
            .field("running", &self.running)
            .field("closing", &self.closing)
            .finish_non_exhaustive()
    }
}

/// Where downloaded installers are kept: `%LOCALAPPDATA%\lumap\updates` (or the config
/// directory's sibling when `LUMAP_CONFIG_DIR` is set, which the tests use).
/// Returns `None` rather than falling back to shared `std::env::temp_dir()`.
pub fn downloads_dir() -> Option<PathBuf> {
    match std::env::var_os("LUMAP_CONFIG_DIR") {
        Some(d) => Some(PathBuf::from(d).join("updates")),
        None => crate::folders::local_data_dir().map(|d| d.join("lumap").join("updates")),
    }
}

/// Seconds since the Unix epoch, now.
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Updater {
    /// An updater for the running build, fetching with `curl` (with nothing at all in a test
    /// build: see [`worker::default_fetcher`]).
    pub fn new() -> Self {
        let (dir, can_install) = match downloads_dir() {
            Some(d) => (d, installer_supported()),
            None => (PathBuf::new(), false),
        };
        let mut updater = Self::with_shared(
            worker::default_fetcher(),
            dir,
            Version::running(),
            Instant::now(),
        );
        updater.can_install = can_install;
        updater
    }

    /// An updater with every outside dependency passed in. The rules in [`flow`] hold the
    /// same whatever fetches: this only changes where releases come from.
    pub fn with(
        fetcher: impl Fetcher + Sync,
        dir: PathBuf,
        running: Option<Version>,
        launched: Instant,
    ) -> Self {
        Self::with_shared(std::sync::Arc::new(fetcher), dir, running, launched)
    }

    /// [`Updater::with`] for a fetcher already shared.
    pub fn with_shared(
        fetcher: std::sync::Arc<dyn Fetcher + Sync>,
        dir: PathBuf,
        running: Option<Version>,
        launched: Instant,
    ) -> Self {
        Self {
            worker: Worker::shared(fetcher),
            dir,
            launched,
            running,
            closing: false,
            can_install: true,
            check_requested: false,
            in_flight: None,
            check_feedback: None,
        }
    }

    /// The version this build runs as, when it is a release.
    #[cfg(test)]
    pub fn running(&self) -> Option<Version> {
        self.running
    }

    /// Reconciles the settings with what the last run handed over. Returns the line for the
    /// status bar, if there is news.
    pub fn startup(&self, settings: &mut UpdateSettings) -> Option<String> {
        let news = flow::on_startup(settings, self.running);
        match news {
            StartupNews::None => None,
            StartupNews::Installed(v) => {
                worker::discard_downloads(&self.dir);
                Some(format!("Updated to lumap {v}."))
            }
            StartupNews::InstallFailed(v) => Some(format!(
                "The lumap {v} update did not finish; it is ready to try again."
            )),
            StartupNews::Abandoned(v) => {
                worker::discard_downloads(&self.dir);
                Some(format!(
                    "The lumap {v} update failed too often; it will be offered again later."
                ))
            }
        }
    }

    /// One step: starts the work the state asks for, applies what the worker finished, and
    /// returns a line for the status bar when something changed. Cheap when idle.
    pub fn tick(
        &mut self,
        settings: &mut UpdateSettings,
        moment: Moment,
        now_unix: u64,
    ) -> Option<String> {
        let mut message = None;
        if let Some(event) = self.worker.poll() {
            message = self.apply(settings, event, now_unix);
        }
        if self.worker.busy() || self.closing {
            return message;
        }
        // A click is an explicit request: it overrides automatic-update preferences and the
        // startup delay, but never the live-show/projector safety restriction.
        if self.check_requested {
            if self.running.is_none() {
                self.check_requested = false;
                let detail = "This is a development build; updates come from the repository.";
                self.check_feedback = Some(detail.into());
                return Some(detail.into());
            }
            if moment.allows_fetching() {
                self.check_requested = false;
                self.in_flight = Some(CheckKind::Manual);
                if let Some(current) = self.running {
                    self.worker.start_check(current);
                }
            }
            return message;
        }
        let due = check_due(
            settings
                .last_check
                .map(|s| UNIX_EPOCH + Duration::from_secs(s)),
            UNIX_EPOCH + Duration::from_secs(now_unix),
            flow::CHECK_EVERY,
        );
        if let Some(current) = self.running {
            if flow::should_check(settings, moment, due, false) {
                self.in_flight = Some(CheckKind::Auto);
                self.worker.start_check(current);
                return message;
            }
        }
        if self.can_install && flow::should_download(settings, moment) {
            if self.dir.as_os_str().is_empty() {
                return Some(
                    "Could not locate a private user data folder for update downloads.".into(),
                );
            }
            if let Some(p) = &settings.pending {
                self.worker
                    .start_download_for(p.clone(), self.dir.clone(), self.running);
            }
        }
        message
    }

    fn apply(
        &mut self,
        settings: &mut UpdateSettings,
        event: Event,
        now_unix: u64,
    ) -> Option<String> {
        match event {
            Event::Checked(Ok(offer)) => {
                let manual = self.in_flight.take() == Some(CheckKind::Manual);
                settings.last_check = Some(now_unix);
                let news = flow::after_check(settings, offer.as_ref());
                if settings.pending.is_none() {
                    worker::discard_downloads(&self.dir);
                }
                let result = settings.pending.as_ref().map_or_else(
                    || "No newer installable release found. You're up to date.".to_string(),
                    |p| format!("lumap {} is available.", p.version),
                );
                log::info!(
                    event = lumap_core::flight::UPDATE_DECIDED,
                    what = "checked",
                    asked = manual,
                    offered = settings.pending.as_ref().map_or("", |p| p.version.as_str());
                    "update check: {result}"
                );
                self.check_feedback = Some(result.clone());
                news.or_else(|| manual.then_some(result))
            }
            Event::Checked(Err(why)) => {
                let manual = self.in_flight.take() == Some(CheckKind::Manual);
                log::info!(
                    event = lumap_core::flight::UPDATE_DECIDED,
                    what = "check failed",
                    asked = manual;
                    "update check failed: {why}"
                );
                let result = format!("Couldn't check for updates: {why}");
                self.check_feedback = Some(result.clone());
                manual.then_some(result)
            }
            Event::Downloaded(Ok((_, sha))) => {
                if let Some(p) = settings.pending.as_mut() {
                    p.sha256 = Some(sha);
                }
                flow::download_succeeded(settings)
            }
            Event::Downloaded(Err(why)) => Some(flow::download_failed(settings, &why)),
        }
    }

    /// Acts on a click in the status bar or the settings. `moment` is what the app is doing
    /// when the request is carried out (after any save prompt): installing is refused during a
    /// show or with a projector window open. Returns a line for the status bar.
    pub fn request(
        &mut self,
        settings: &mut UpdateSettings,
        request: Request,
        moment: Moment,
        now_unix: u64,
    ) -> Option<String> {
        log::info!(
            event = lumap_core::flight::UPDATE_DECIDED,
            what:? = request;
            "update: {request:?} was asked for"
        );
        if request == Request::Install {
            if let Some(why) = flow::install_refusal(moment) {
                log::info!(
                    event = lumap_core::flight::UPDATE_DECIDED,
                    what = "install refused";
                    "update: install refused: {why}"
                );
                return Some(why.into());
            }
        }
        match request {
            Request::Download => {
                if !self.can_install {
                    return Some(
                        "Automatic installer downloads are only available on Windows.".into(),
                    );
                }
                flow::request_download(settings);
                None
            }
            Request::Install => {
                if !self.can_install {
                    return Some(
                        "In-app updates use the Windows installer; download this platform's release build from GitHub."
                            .into(),
                    );
                }
                let p = settings.pending.clone()?;
                if p.stage != Stage::Ready {
                    return None;
                }
                if self.dir.as_os_str().is_empty() {
                    return Some(
                        "Could not locate a private user data folder for update downloads.".into(),
                    );
                }
                if let Some(running) = self.running {
                    if p.version().is_none_or(|v| v <= running) {
                        settings.pending = None;
                        worker::discard_downloads(&self.dir);
                        return Some(
                            "This update is older than the lumap you have. Nothing was installed."
                                .into(),
                        );
                    }
                }
                if !is_safe_installer_name(&p.installer_name) {
                    settings.pending = None;
                    worker::discard_downloads(&self.dir);
                    return Some("Rejected an invalid installer filename.".into());
                }
                let installer = worker::installer_path(&self.dir, &p);
                if !installer.is_file() {
                    if let Some(p) = settings.pending.as_mut() {
                        p.stage = Stage::Downloading;
                        p.sha256 = None;
                    }
                    return Some("The installer went missing; downloading it again.".into());
                }
                let Some(expected_sha) = p.sha256.as_deref() else {
                    if let Some(p) = settings.pending.as_mut() {
                        p.stage = Stage::Downloading;
                    }
                    return Some(
                        "Installer verification hash missing; downloading it again.".into(),
                    );
                };
                match sha256_file_hex(&installer) {
                    Ok(actual) if actual.eq_ignore_ascii_case(expected_sha) => {}
                    _ => {
                        let _ = std::fs::remove_file(&installer);
                        if let Some(p) = settings.pending.as_mut() {
                            p.stage = Stage::Downloading;
                            p.sha256 = None;
                        }
                        return Some(
                            "The installer checksum changed on disk; downloading it again.".into(),
                        );
                    }
                }
                match worker::launch_installer(&installer) {
                    Ok(()) => {
                        flow::start_install(settings);
                        self.closing = true;
                        Some(format!(
                            "Installing lumap {}; lumap will reopen.",
                            p.version
                        ))
                    }
                    Err(why) => Some(flow::download_failed(settings, &why)),
                }
            }
            Request::Later => {
                flow::remind_later(settings, now_unix);
                None
            }
            Request::Skip => {
                flow::skip(settings);
                worker::discard_downloads(&self.dir);
                None
            }
            Request::CheckNow => {
                self.check_requested = true;
                self.check_feedback = None;
                settings.quiet_until = None;
                // An explicit check lets the user reconsider a version previously skipped.
                settings.skipped = None;
                Some("Checking for a newer lumap.".into())
            }
        }
    }

    /// The live state of the one-click update controls.
    pub fn check_ui(&self, moment: Moment) -> CheckUi {
        let safe = moment.allows_fetching();
        let checking = self.check_requested || self.in_flight.is_some();
        let enabled = safe && !checking && !self.worker.busy() && !self.closing;
        let detail = if !safe {
            "Close projector windows and leave show mode to check for updates.".to_string()
        } else if checking {
            "Checking GitHub releases…".to_string()
        } else if self.worker.busy() {
            "An update is downloading and being verified…".to_string()
        } else {
            self.check_feedback.clone().unwrap_or_else(|| {
                "Check GitHub releases for a newer version. Installing always asks first.".into()
            })
        };
        CheckUi {
            checking,
            enabled,
            detail,
            install_refused: flow::install_refusal(moment).map(str::to_string),
        }
    }

    /// What the status bar shows.
    pub fn banner(settings: &UpdateSettings, moment: Moment, now_unix: u64) -> Banner {
        flow::banner(settings, moment, now_unix)
    }

    /// The moment, from what the editor knows and when it launched. `show_mode` and
    /// `outputs_open` are the plain facts; `room_idle` says the room has only been idling.
    pub fn moment(
        &self,
        show_mode: bool,
        outputs_open: bool,
        room_idle: bool,
        now: Instant,
    ) -> Moment {
        Moment {
            show_mode,
            outputs_open,
            since_launch: now.saturating_duration_since(self.launched),
            room_idle,
        }
    }
}

impl Default for Updater {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use flow::Mode;
    use offer::{sha256_hex, LATEST_RELEASE_API};
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    #[derive(Default, Clone)]
    struct Fake {
        texts: Arc<Mutex<HashMap<String, String>>>,
        files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    }

    impl Fetcher for Fake {
        fn text(&self, url: &str) -> Result<String, String> {
            self.texts
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| format!("404 {url}"))
        }

        fn download(&self, url: &str, to: &Path) -> Result<(), String> {
            let body = self
                .files
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| format!("404 {url}"))?;
            std::fs::write(to, body).map_err(|e| e.to_string())
        }
    }

    const EXE: &str =
        "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe";
    const SHA: &str =
        "https://github.com/tochi-mba/lumap/releases/download/v0.4.0/lumap-Setup-0.4.0.exe.sha256";

    fn fake_with_release() -> Fake {
        let fake = Fake::default();
        let body = b"the installer".to_vec();
        fake.texts.lock().unwrap().insert(
            LATEST_RELEASE_API.into(),
            format!(r#"{{"tag_name":"v0.4.0","assets":[{{"name":"lumap-Setup-0.4.0.exe","browser_download_url":"{EXE}","size":13}},{{"name":"lumap-Setup-0.4.0.exe.sha256","browser_download_url":"{SHA}"}}]}}"#),
        );
        fake.texts.lock().unwrap().insert(
            SHA.into(),
            format!("{}  lumap-Setup-0.4.0.exe", sha256_hex(&body)),
        );
        fake.files.lock().unwrap().insert(EXE.into(), body);
        fake
    }

    fn calm() -> Moment {
        Moment {
            show_mode: false,
            outputs_open: false,
            since_launch: flow::STARTUP_DELAY,
            room_idle: false,
        }
    }

    /// Ticks until the worker is idle and returns every message in order.
    fn settle(u: &mut Updater, s: &mut UpdateSettings, moment: Moment, now: u64) -> Vec<String> {
        let mut out = Vec::new();
        for _ in 0..50 {
            if u.worker.busy() {
                if let Some(event) = u.worker.wait(Duration::from_secs(10)) {
                    out.extend(u.apply(s, event, now));
                }
            }
            match u.tick(s, moment, now) {
                Some(m) => out.push(m),
                None if !u.worker.busy() => return out,
                None => {}
            }
        }
        out
    }

    #[test]
    fn notify_mode_checks_offers_downloads_on_request_and_installs_on_request() {
        let dir = tempfile::tempdir().unwrap();
        let mut u = Updater::with(
            fake_with_release(),
            dir.path().join("updates"),
            Version::parse("0.3.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Notify,
            ..UpdateSettings::default()
        };
        assert_eq!(u.startup(&mut s), None);
        let now = 1_700_000_000;

        assert!(u
            .tick(
                &mut s,
                Moment {
                    show_mode: true,
                    ..calm()
                },
                now
            )
            .is_none());
        assert!(!u.worker.busy(), "nothing happens during a show");

        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec!["lumap 0.4.0 is available.".to_string()]
        );
        assert_eq!(s.last_check, Some(now));
        assert_eq!(
            Updater::banner(&s, calm(), now),
            Banner::Available("lumap 0.4.0 (1 MB)".into())
        );
        assert!(
            settle(&mut u, &mut s, calm(), now).is_empty(),
            "a day has not passed"
        );

        assert_eq!(
            u.request(&mut s, Request::Install, calm(), now),
            None,
            "nothing to install yet"
        );
        u.request(&mut s, Request::Download, calm(), now);
        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec!["lumap 0.4.0 is ready to install.".to_string()]
        );
        assert_eq!(
            Updater::banner(&s, calm(), now),
            Banner::Ready("lumap 0.4.0 is ready".into())
        );
        assert!(dir
            .path()
            .join("updates")
            .join("lumap-Setup-0.4.0.exe")
            .is_file());

        // The "installer" is not a program, so launching it fails and the failure is counted.
        let message = u.request(&mut s, Request::Install, calm(), now).unwrap();
        assert!(message.contains("failed"), "{message}");
        assert!(!u.closing);
        assert_eq!(s.pending.as_ref().unwrap().failures, 1);

        u.request(&mut s, Request::Later, calm(), now);
        assert_eq!(Updater::banner(&s, calm(), now), Banner::None);
        u.request(&mut s, Request::Skip, calm(), now);
        assert!(s.pending.is_none());
        assert!(!dir
            .path()
            .join("updates")
            .join("lumap-Setup-0.4.0.exe")
            .exists());
        assert_eq!(
            u.request(&mut s, Request::CheckNow, calm(), now),
            Some("Checking for a newer lumap.".into())
        );
        // An explicit Check now intentionally clears Skip so the user can reconsider
        // a version they previously dismissed.
        assert!(s.skipped.is_none());
        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec!["lumap 0.4.0 is available.".to_string()]
        );
        assert!(format!("{u:?}").contains("closing: false"));
    }

    #[test]
    fn download_mode_downloads_by_itself_and_a_missing_installer_is_fetched_again() {
        let dir = tempfile::tempdir().unwrap();
        let fake = fake_with_release();
        let mut u = Updater::with(
            fake.clone(),
            dir.path().join("updates"),
            Version::parse("0.3.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Download,
            ..UpdateSettings::default()
        };
        let now = 1_700_000_000;
        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec![
                "lumap 0.4.0 is available.".to_string(),
                "lumap 0.4.0 is ready to install.".to_string()
            ]
        );
        std::fs::remove_file(dir.path().join("updates").join("lumap-Setup-0.4.0.exe")).unwrap();
        assert_eq!(
            u.request(&mut s, Request::Install, calm(), now),
            Some("The installer went missing; downloading it again.".into())
        );
        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec!["lumap 0.4.0 is ready to install.".to_string()]
        );

        // The release is withdrawn: the next check drops the offer and the file.
        fake.texts.lock().unwrap().insert(
            LATEST_RELEASE_API.into(),
            r#"{"tag_name":"v0.3.0","assets":[]}"#.into(),
        );
        u.request(&mut s, Request::CheckNow, calm(), now);
        assert_eq!(
            settle(&mut u, &mut s, calm(), now),
            vec!["That update is no longer offered.".to_string()]
        );
        assert!(!dir
            .path()
            .join("updates")
            .join("lumap-Setup-0.4.0.exe")
            .exists());
    }

    #[test]
    fn failures_are_logged_not_shown_and_a_bad_download_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        let mut u = Updater::with(
            fake.clone(),
            dir.path().to_path_buf(),
            Version::parse("0.3.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Notify,
            ..UpdateSettings::default()
        };
        assert!(
            settle(&mut u, &mut s, calm(), 5).is_empty(),
            "a failed check says nothing"
        );
        assert_eq!(s.last_check, None);

        let good = fake_with_release();
        fake.texts.lock().unwrap().insert(
            LATEST_RELEASE_API.into(),
            good.texts.lock().unwrap()[LATEST_RELEASE_API].clone(),
        );
        fake.texts.lock().unwrap().insert(SHA.into(), "0000000000000000000000000000000000000000000000000000000000000000  lumap-Setup-0.4.0.exe".into());
        fake.files.lock().unwrap().insert(EXE.into(), b"x".to_vec());
        u.request(&mut s, Request::CheckNow, calm(), 5);
        settle(&mut u, &mut s, calm(), 5);
        u.request(&mut s, Request::Download, calm(), 5);
        let messages = settle(&mut u, &mut s, calm(), 5);
        assert!(messages[0].contains("does not match"), "{messages:?}");
        assert_eq!(s.pending.as_ref().unwrap().failures, 1);
    }

    #[test]
    fn a_development_build_never_updates_but_says_so_when_asked() {
        let dir = tempfile::tempdir().unwrap();
        let mut u = Updater::with(
            fake_with_release(),
            dir.path().to_path_buf(),
            None,
            Instant::now(),
        );
        let mut s = UpdateSettings::default();
        assert!(settle(&mut u, &mut s, calm(), 5).is_empty());
        assert_eq!(u.running(), None);
        u.request(&mut s, Request::CheckNow, calm(), 5);
        assert_eq!(
            u.tick(&mut s, calm(), 5),
            Some("This is a development build; updates come from the repository.".into())
        );
    }

    #[test]
    fn startup_news_and_the_moment() {
        let dir = tempfile::tempdir().unwrap();
        let launched = Instant::now();
        let u = Updater::with(
            Fake::default(),
            dir.path().to_path_buf(),
            Version::parse("0.4.0"),
            launched,
        );
        let mut s = UpdateSettings {
            pending: Some(flow::Pending {
                version: "0.4.0".into(),
                stage: Stage::Installing,
                ..flow::Pending::default()
            }),
            ..UpdateSettings::default()
        };
        std::fs::write(dir.path().join("lumap-Setup-0.4.0.exe"), b"x").unwrap();
        assert_eq!(u.startup(&mut s), Some("Updated to lumap 0.4.0.".into()));
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe").exists());

        s.pending = Some(flow::Pending {
            version: "0.5.0".into(),
            stage: Stage::Installing,
            ..flow::Pending::default()
        });
        assert_eq!(
            u.startup(&mut s),
            Some("The lumap 0.5.0 update did not finish; it is ready to try again.".into())
        );
        s.pending.as_mut().unwrap().stage = Stage::Installing;
        s.pending.as_mut().unwrap().failures = flow::MOST_FAILURES - 1;
        assert_eq!(
            u.startup(&mut s),
            Some("The lumap 0.5.0 update failed too often; it will be offered again later.".into())
        );

        let m = u.moment(true, false, false, launched + Duration::from_secs(3));
        assert_eq!(
            m,
            Moment {
                show_mode: true,
                outputs_open: false,
                since_launch: Duration::from_secs(3),
                room_idle: false,
            }
        );
        assert!(!m.allows_update_work());
        assert!(now_unix() > 1_600_000_000);
        assert!(downloads_dir().is_some_and(|d| d.ends_with("updates")));
    }

    #[test]
    fn install_refuses_downgrade_or_same_version_from_persisted_ready_state() {
        let dir = tempfile::tempdir().unwrap();
        let updates = dir.path().join("updates");
        std::fs::create_dir_all(&updates).unwrap();
        let installer = updates.join("lumap-Setup-0.3.0.exe");
        let bytes = b"older-installer";
        std::fs::write(&installer, bytes).unwrap();
        let mut u = Updater::with(
            Fake::default(),
            updates.clone(),
            Version::parse("0.4.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Download,
            pending: Some(flow::Pending {
                version: "0.3.0".into(),
                installer_name: "lumap-Setup-0.3.0.exe".into(),
                stage: Stage::Ready,
                sha256: Some(sha256_hex(bytes)),
                ..flow::Pending::default()
            }),
            ..UpdateSettings::default()
        };
        let msg = u
            .request(&mut s, Request::Install, calm(), 1_700_000_000)
            .unwrap();
        assert!(msg.contains("older than the lumap you have"), "{msg}");
        assert!(!u.closing);
        assert!(s.pending.is_none());
        assert!(!installer.exists());
    }

    #[test]
    fn install_re_verifies_checksum_and_os_gate_blocks_download() {
        let dir = tempfile::tempdir().unwrap();
        let fake = fake_with_release();
        let mut u = Updater::with(
            fake.clone(),
            dir.path().join("updates"),
            Version::parse("0.3.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Download,
            ..UpdateSettings::default()
        };
        let now = 1_700_000_000;
        let _ = settle(&mut u, &mut s, calm(), now);
        assert!(s.pending.as_ref().unwrap().sha256.is_some());
        let installer = dir.path().join("updates").join("lumap-Setup-0.4.0.exe");
        std::fs::write(&installer, b"tampered-before-install").unwrap();
        let msg = u.request(&mut s, Request::Install, calm(), now).unwrap();
        assert!(msg.contains("checksum changed"), "{msg}");
        assert!(!installer.exists());
        assert_eq!(s.pending.as_ref().unwrap().stage, Stage::Downloading);

        // Non-Windows OS gate prevents automatic download / install.
        u.can_install = false;
        s.pending.as_mut().unwrap().stage = Stage::Available;
        assert!(u.request(&mut s, Request::Download, calm(), now).is_some());
        assert!(settle(&mut u, &mut s, calm(), now).is_empty());
        assert_eq!(s.pending.as_ref().unwrap().stage, Stage::Available);
    }

    #[test]
    fn install_is_refused_during_a_show_or_with_a_projector_open_and_nothing_is_touched() {
        let dir = tempfile::tempdir().unwrap();
        let mut u = Updater::with(
            fake_with_release(),
            dir.path().join("updates"),
            Version::parse("0.3.0"),
            Instant::now(),
        );
        let mut s = UpdateSettings {
            mode: Mode::Download,
            ..UpdateSettings::default()
        };
        let now = 1_700_000_000;
        let _ = settle(&mut u, &mut s, calm(), now);
        assert_eq!(s.pending.as_ref().unwrap().stage, Stage::Ready);
        let installer = dir.path().join("updates").join("lumap-Setup-0.4.0.exe");
        assert!(installer.is_file());
        let ready = s.clone();

        let show = Moment {
            show_mode: true,
            ..calm()
        };
        let projector = Moment {
            outputs_open: true,
            ..calm()
        };
        let idle_projector = Moment {
            room_idle: true,
            ..projector
        };
        for (moment, why) in [
            (show, flow::INSTALL_WAITS_FOR_SHOW),
            (projector, flow::INSTALL_WAITS_FOR_OUTPUTS),
            (idle_projector, flow::INSTALL_WAITS_FOR_OUTPUTS),
        ] {
            assert_eq!(
                u.request(&mut s, Request::Install, moment, now),
                Some(why.to_string())
            );
            assert!(!u.closing, "no installer is started");
            assert_eq!(s, ready, "the settings are left as they were");
            assert!(installer.is_file(), "the verified installer stays");
            assert_eq!(u.check_ui(moment).install_refused.as_deref(), Some(why));
        }
        assert_eq!(u.check_ui(calm()).install_refused, None);
    }
}
