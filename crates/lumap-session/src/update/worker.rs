//! The network and file side of updating, on a background thread: ask GitHub for the latest
//! release, download the installer and its checksum, verify, keep the verified installer on
//! disk, and hand it to Windows when the user says so. The checksum is an integrity check: it
//! comes from the same release as the installer, so it is not proof of who made it.
//!
//! Fetching goes through [`Fetcher`]. The default one runs `curl`, which Windows 10 1803+ (the
//! installer's floor), macOS and nearly every Linux ship, so lumap carries no HTTP stack; the
//! tests use a fake. A test build (see [`crate::folders::TEST_SANDBOX`]) never reaches the
//! network: its default fetcher is [`NoNetwork`], and [`Curl`] itself refuses to run in one.

use super::flow::Pending;
use super::offer::{
    is_hosted_release_asset, is_safe_installer_name, verify_sha256_file, Offer, Version,
    LATEST_RELEASE_API,
};
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Something that fetches URLs.
pub trait Fetcher: Send + 'static {
    /// The body at `url` as text.
    fn text(&self, url: &str) -> Result<String, String>;
    /// Saves the body at `url` to `to`.
    fn download(&self, url: &str, to: &Path) -> Result<(), String>;
}

/// Why a test build fetches nothing.
pub const NO_NETWORK_IN_TESTS: &str = "a test build never reaches the network";

/// A fetcher that refuses everything: the default in a test build.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoNetwork;

impl Fetcher for NoNetwork {
    fn text(&self, _url: &str) -> Result<String, String> {
        Err(NO_NETWORK_IN_TESTS.into())
    }

    fn download(&self, _url: &str, _to: &Path) -> Result<(), String> {
        Err(NO_NETWORK_IN_TESTS.into())
    }
}

/// The fetcher the running app uses: [`Curl`], or [`NoNetwork`] in a test build.
pub fn default_fetcher() -> Arc<dyn Fetcher + Sync> {
    if crate::folders::TEST_SANDBOX {
        Arc::new(NoNetwork)
    } else {
        Arc::new(Curl)
    }
}

/// How long and how large one fetch may be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The whole transfer, connecting included, in seconds.
    pub max_seconds: u32,
    /// The largest body accepted, in bytes.
    pub max_bytes: u64,
}

/// The release JSON and the `.sha256`: 30 s as before, and 4 MiB, far above any release
/// description (GitHub caps release notes at 125,000 characters).
pub const TEXT_LIMITS: Limits = Limits {
    max_seconds: 30,
    max_bytes: 4 << 20,
};

/// The installer: 30 minutes as before, and 1 GiB, several times the installer with its bundled
/// ffmpeg, so a runaway or substituted body cannot fill the disk.
pub const INSTALLER_LIMITS: Limits = Limits {
    max_seconds: 1800,
    max_bytes: 1 << 30,
};

/// The most redirects followed. GitHub needs one (a release asset to its storage host, or a
/// renamed repository to its new name); curl's own default is 50.
pub const MAX_REDIRECTS: u32 = 5;

/// The longest wait for a connection, in seconds, so a dead network fails a 30-minute download
/// quickly; for a text fetch it equals the whole limit and changes nothing.
pub const CONNECT_SECONDS: u32 = 30;

/// Everything `curl` is given for `url`, in order. Every flag here is printed by
/// `curl --help all` of the curl that ships with Windows 10 and 11, and all of them predate the
/// curl in Windows 10 1803, the installer's floor.
///
/// - `-q` (`--disable`), first because curl only honours it there: a `.curlrc` in the user's
///   profile is not read, so it cannot add `--insecure`, a proxy, credentials, an output file
///   or anything else to these requests. curl still reads its environment variables (a proxy
///   in `HTTPS_PROXY`, `CURL_CA_BUNDLE`, `SSLKEYLOGFILE`): only the config file is shut out. curl reads `.netrc` only when asked (`--netrc`), so
///   with the config file off no credentials are sent.
/// - `--proto =https` and `--proto-redir =https`: the request and every redirect may only be
///   https, never http, `file:` or any other protocol.
/// - `--fail`: an HTTP error status is a failure, not an error page saved as the installer.
/// - `--silent --show-error`: no progress meter on a pipe nobody reads, but a failure still says
///   why.
/// - `--location` with `--max-redirs`: follow GitHub's redirect to its storage host (see
///   [`super::offer::is_hosted_release_asset`] for why that is sound), but not a long chain.
/// - `--connect-timeout` and `--max-time`: a fetch can neither hang on connecting nor run on.
/// - `--max-filesize`: a body larger than the limit is refused before it is saved when the
///   server states its size (GitHub does), and newer curls also stop mid-transfer.
/// - `--user-agent` and `--header`: GitHub's API asks for both.
///
/// Never given: `--insecure`/`-k` (certificates are always verified), `--user`, `--netrc`,
/// `--config`, `--cookie`.
#[must_use]
pub fn curl_args(url: &str, limits: Limits) -> Vec<String> {
    let mut args: Vec<String> = [
        "-q",
        "--proto",
        "=https",
        "--proto-redir",
        "=https",
        "--fail",
        "--silent",
        "--show-error",
        "--location",
        "--max-redirs",
    ]
    .map(String::from)
    .into();
    args.push(MAX_REDIRECTS.to_string());
    args.push("--connect-timeout".into());
    args.push(CONNECT_SECONDS.to_string());
    args.push("--max-time".into());
    args.push(limits.max_seconds.to_string());
    args.push("--max-filesize".into());
    args.push(limits.max_bytes.to_string());
    args.extend(
        [
            "--user-agent",
            concat!("lumap/", env!("CARGO_PKG_VERSION")),
            "--header",
            "Accept: application/vnd.github+json",
            "--",
            url,
        ]
        .map(String::from),
    );
    args
}

/// `curl` from the PATH with [`curl_args`]. Refuses in a test build, so no test can reach the
/// real network through it.
#[derive(Debug, Clone, Default)]
pub struct Curl;

impl Curl {
    fn command(url: &str, limits: Limits) -> Command {
        let root = std::env::var_os("SystemRoot");
        let mut c =
            lumap_sources::live_input::background(curl_program(root.as_deref(), Path::is_file));
        c.env_remove("CURL_CA_BUNDLE")
            .env_remove("SSL_CERT_FILE")
            .env_remove("SSL_CERT_DIR")
            .env_remove("SSLKEYLOGFILE");
        c.args(curl_args(url, limits));
        c
    }
}

/// The curl to run: `<SystemRoot>\System32\curl.exe` on Windows when it is there, `/usr/bin/curl`
/// on Unix when it is there, else `curl` from the path. A bare name is looked for in lumap's own
/// folder first on Windows, so a `curl.exe` dropped beside a per-user install would otherwise be
/// the one that runs.
#[must_use]
pub fn curl_program(system_root: Option<&OsStr>, is_file: impl Fn(&Path) -> bool) -> PathBuf {
    if let Some(shipped) = system_root
        .map(|root| Path::new(root).join("System32").join("curl.exe"))
        .filter(|path| is_file(path))
    {
        return shipped;
    }
    let unix_curl = Path::new("/usr/bin/curl");
    if system_root.is_none() && is_file(unix_curl) {
        return unix_curl.to_path_buf();
    }
    PathBuf::from("curl")
}

impl Fetcher for Curl {
    fn text(&self, url: &str) -> Result<String, String> {
        if crate::folders::TEST_SANDBOX {
            return NoNetwork.text(url);
        }
        let out = Self::command(url, TEXT_LIMITS)
            .output()
            .map_err(|e| format!("cannot run curl: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        String::from_utf8(out.stdout).map_err(|e| e.to_string())
    }

    fn download(&self, url: &str, to: &Path) -> Result<(), String> {
        if crate::folders::TEST_SANDBOX {
            return NoNetwork.download(url, to);
        }
        let out = Self::command(url, INSTALLER_LIMITS)
            .arg("--output")
            .arg(to)
            .output()
            .map_err(|e| format!("cannot run curl: {e}"))?;
        if !out.status.success() {
            return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
        }
        Ok(())
    }
}

/// What the worker reports back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A check finished: the offer, or none, or why it failed.
    Checked(Result<Option<Offer>, String>),
    /// A download finished: where the verified installer is and its SHA-256 hex digest, or why it failed.
    Downloaded(Result<(PathBuf, String), String>),
}

/// Asks about the latest release.
pub fn check(fetcher: &dyn Fetcher, current: Version) -> Result<Option<Offer>, String> {
    let json = fetcher.text(LATEST_RELEASE_API)?;
    Ok(Offer::from_release_json(&json, current))
}

/// Where a pending update's installer lives.
pub fn installer_path(dir: &Path, pending: &Pending) -> PathBuf {
    dir.join(&pending.installer_name)
}

fn verify_expected_size(path: &Path, expected: u64) -> Result<(), String> {
    if expected > 0 {
        let actual = std::fs::metadata(path).map_err(|e| e.to_string())?.len();
        if actual != expected {
            return Err("The download did not arrive whole. Nothing was installed.".into());
        }
    }
    Ok(())
}

/// Downloads the installer and its checksum into `dir`, verifies them stream-wise, and leaves
/// only the verified installer behind. A verified installer already there is reused.
///
/// The `.sha256` comes from the same release as the installer, so it proves the download was
/// not damaged or cut short, not who made it (see [`verify_sha256_file`]). Both URLs must name
/// a file of this repository's releases ([`is_hosted_release_asset`]), checked again here
/// because the pending download is read back from the settings file.
pub fn download(
    fetcher: &dyn Fetcher,
    pending: &Pending,
    dir: &Path,
) -> Result<(PathBuf, String), String> {
    download_for(fetcher, pending, dir, Version::running())
}

/// Same as [`download`], checking `pending.version()` is strictly newer than `current` when
/// `current` is `Some`.
pub fn download_for(
    fetcher: &dyn Fetcher,
    pending: &Pending,
    dir: &Path,
    current: Option<Version>,
) -> Result<(PathBuf, String), String> {
    if let Some(cur) = current {
        if pending.version().is_none_or(|v| v <= cur) {
            return Err(
                "This update is older than the lumap you have. Nothing was installed.".into(),
            );
        }
    }
    if !is_safe_installer_name(&pending.installer_name) {
        return Err("the installer filename is invalid".into());
    }
    if !is_hosted_release_asset(&pending.installer_url)
        || !is_hosted_release_asset(&pending.checksum_url)
    {
        return Err("the installer is not hosted by the lumap repository".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let checksum = fetcher.text(&pending.checksum_url)?;
    let target = installer_path(dir, pending);
    if target.is_file() {
        if verify_expected_size(&target, pending.size).is_ok() {
            if let Ok(hash) = verify_sha256_file(&target, &checksum, &pending.installer_name) {
                return Ok((target, hash));
            }
        }
        let _ = std::fs::remove_file(&target);
    }
    let part = target.with_extension("exe.part");
    let result = fetcher
        .download(&pending.installer_url, &part)
        .and_then(|()| {
            verify_expected_size(&part, pending.size)?;
            let hash = verify_sha256_file(&part, &checksum, &pending.installer_name)?;
            std::fs::rename(&part, &target).map_err(|e| e.to_string())?;
            Ok((target.clone(), hash))
        });
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}

/// Deletes every downloaded installer; called when an offer is withdrawn, skipped or installed.
pub fn discard_downloads(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("lumap-Setup-") {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// The arguments the installer is run with: silent with a progress bar, close the running
/// lumap, and reopen it afterwards.
pub const INSTALL_ARGS: [&str; 5] = [
    "/SILENT",
    "/SUPPRESSMSGBOXES",
    "/NORESTART",
    "/CLOSEAPPLICATIONS",
    "/relaunch=1",
];

/// Starts the verified installer and returns at once; the caller closes the app.
pub fn launch_installer(installer: &Path) -> Result<(), String> {
    Command::new(installer)
        .args(INSTALL_ARGS)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("cannot start {}: {e}", installer.display()))
}

/// A background thread doing one job at a time, reporting through a channel.
pub struct Worker {
    tx: Sender<Event>,
    rx: Receiver<Event>,
    fetcher: Arc<dyn Fetcher + Sync>,
    busy: bool,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Worker")
            .field("busy", &self.busy)
            .finish_non_exhaustive()
    }
}

impl Worker {
    /// A worker that fetches with `fetcher`.
    pub fn new(fetcher: impl Fetcher + Sync) -> Self {
        Self::shared(Arc::new(fetcher))
    }

    /// A worker that fetches with a fetcher already shared.
    pub fn shared(fetcher: Arc<dyn Fetcher + Sync>) -> Self {
        let (tx, rx) = channel();
        Self {
            tx,
            rx,
            fetcher,
            busy: false,
        }
    }

    /// Whether a job is running.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// Starts a check unless a job is running.
    pub fn start_check(&mut self, current: Version) {
        if self.busy {
            return;
        }
        self.busy = true;
        let (tx, fetcher) = (self.tx.clone(), Arc::clone(&self.fetcher));
        self.spawn(move || {
            let _ = tx.send(Event::Checked(check(fetcher.as_ref(), current)));
        });
    }

    /// Starts a download unless a job is running, enforcing anti-downgrade against
    /// [`Version::running`].
    pub fn start_download(&mut self, pending: Pending, dir: PathBuf) {
        self.start_download_for(pending, dir, Version::running());
    }

    /// Starts a download unless a job is running, enforcing anti-downgrade against `current`.
    pub fn start_download_for(&mut self, pending: Pending, dir: PathBuf, current: Option<Version>) {
        if self.busy {
            return;
        }
        self.busy = true;
        let (tx, fetcher) = (self.tx.clone(), Arc::clone(&self.fetcher));
        self.spawn(move || {
            let _ = tx.send(Event::Downloaded(download_for(
                fetcher.as_ref(),
                &pending,
                &dir,
                current,
            )));
        });
    }

    fn spawn(&self, job: impl FnOnce() + Send + 'static) {
        if std::thread::Builder::new()
            .name("lumap-update".into())
            .spawn(job)
            .is_err()
        {
            let _ = self
                .tx
                .send(Event::Checked(Err("cannot start the update thread".into())));
        }
    }

    /// The next finished job, if any. Never blocks.
    pub fn poll(&mut self) -> Option<Event> {
        let event = self.rx.try_recv().ok()?;
        self.busy = false;
        Some(event)
    }

    /// Waits up to `timeout` for the next finished job.
    #[cfg(test)]
    pub fn wait(&mut self, timeout: std::time::Duration) -> Option<Event> {
        let event = self.rx.recv_timeout(timeout).ok()?;
        self.busy = false;
        Some(event)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::update::offer::sha256_hex;
    use std::collections::HashMap;
    use std::sync::Mutex;
    use std::time::Duration;

    #[derive(Default)]
    struct Fake {
        texts: Mutex<HashMap<String, Result<String, String>>>,
        files: Mutex<HashMap<String, Vec<u8>>>,
        downloads: Mutex<u32>,
    }

    impl Fetcher for Fake {
        fn text(&self, url: &str) -> Result<String, String> {
            self.texts
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .unwrap_or_else(|| Err(format!("404 {url}")))
        }

        fn download(&self, url: &str, to: &Path) -> Result<(), String> {
            *self.downloads.lock().unwrap() += 1;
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

    fn release_json() -> String {
        format!(
            r#"{{"tag_name":"v0.4.0","assets":[{{"name":"lumap-Setup-0.4.0.exe","browser_download_url":"{EXE}","size":9}},{{"name":"lumap-Setup-0.4.0.exe.sha256","browser_download_url":"{SHA}"}}]}}"#
        )
    }

    fn pending() -> Pending {
        Pending {
            version: "0.4.0".into(),
            installer_name: "lumap-Setup-0.4.0.exe".into(),
            installer_url: EXE.into(),
            checksum_url: SHA.into(),
            ..Pending::default()
        }
    }

    #[test]
    fn a_check_parses_the_release_or_reports_the_failure() {
        let fake = Fake::default();
        assert_eq!(
            check(&fake, Version(0, 3, 0)),
            Err(format!("404 {LATEST_RELEASE_API}"))
        );
        fake.texts
            .lock()
            .unwrap()
            .insert(LATEST_RELEASE_API.into(), Ok(release_json()));
        let offer = check(&fake, Version(0, 3, 0)).unwrap().unwrap();
        assert_eq!(offer.version, Version(0, 4, 0));
        assert_eq!(check(&fake, Version(0, 4, 0)).unwrap(), None);
    }

    #[test]
    fn a_download_is_verified_reused_and_cleaned_up() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        let body = b"installer".to_vec();
        fake.files.lock().unwrap().insert(EXE.into(), body.clone());
        assert!(
            download_for(&fake, &pending(), dir.path(), Some(Version(0, 3, 0)))
                .unwrap_err()
                .contains("404"),
            "no checksum yet"
        );
        fake.texts.lock().unwrap().insert(
            SHA.into(),
            Ok(format!("{}  lumap-Setup-0.4.0.exe\n", sha256_hex(&body))),
        );

        let (path, hash) =
            download_for(&fake, &pending(), dir.path(), Some(Version(0, 3, 0))).unwrap();
        assert_eq!(path, dir.path().join("lumap-Setup-0.4.0.exe"));
        assert_eq!(hash, sha256_hex(&body));
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe.part").exists());
        assert_eq!(*fake.downloads.lock().unwrap(), 1);

        assert_eq!(
            download_for(&fake, &pending(), dir.path(), Some(Version(0, 3, 0))).unwrap(),
            (path.clone(), hash)
        );
        assert_eq!(
            *fake.downloads.lock().unwrap(),
            1,
            "a verified installer is reused"
        );

        std::fs::write(&path, b"tampered").unwrap();
        download_for(&fake, &pending(), dir.path(), Some(Version(0, 3, 0))).unwrap();
        assert_eq!(
            std::fs::read(&path).unwrap(),
            body,
            "a tampered file is replaced"
        );
        assert_eq!(*fake.downloads.lock().unwrap(), 2);

        let traversal = Pending {
            installer_name: "../evil.exe".into(),
            ..pending()
        };
        assert!(
            download_for(&fake, &traversal, dir.path(), Some(Version(0, 3, 0)))
                .unwrap_err()
                .contains("filename is invalid")
        );

        fake.files
            .lock()
            .unwrap()
            .insert(EXE.into(), b"wrong".to_vec());
        std::fs::remove_file(&path).unwrap();
        let err = download_for(&fake, &pending(), dir.path(), Some(Version(0, 3, 0))).unwrap_err();
        assert!(err.contains("does not match"), "{err}");
        assert!(!path.exists());
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe.part").exists());

        let foreign = Pending {
            installer_url: "https://evil.example/x.exe".into(),
            ..pending()
        };
        assert!(
            download_for(&fake, &foreign, dir.path(), Some(Version(0, 3, 0)))
                .unwrap_err()
                .contains("not hosted")
        );

        std::fs::write(dir.path().join("lumap-Setup-0.3.0.exe"), b"old").unwrap();
        std::fs::write(dir.path().join("keep.txt"), b"x").unwrap();
        discard_downloads(dir.path());
        assert!(!dir.path().join("lumap-Setup-0.3.0.exe").exists());
        assert!(dir.path().join("keep.txt").exists());
        discard_downloads(&dir.path().join("missing"));
    }

    #[test]
    fn the_worker_runs_one_job_at_a_time_and_reports_back() {
        let fake = Fake::default();
        fake.texts
            .lock()
            .unwrap()
            .insert(LATEST_RELEASE_API.into(), Ok(release_json()));
        let mut w = Worker::new(fake);
        assert!(!w.busy());
        assert!(w.poll().is_none());
        w.start_check(Version(0, 3, 0));
        assert!(w.busy());
        w.start_check(Version(0, 3, 0));
        let event = w.wait(Duration::from_secs(10)).unwrap();
        assert!(matches!(event, Event::Checked(Ok(Some(_)))), "{event:?}");
        assert!(!w.busy());
        assert!(
            w.wait(Duration::from_millis(10)).is_none(),
            "only one job ran"
        );

        let dir = tempfile::tempdir().unwrap();
        w.start_download(pending(), dir.path().to_path_buf());
        let event = w.wait(Duration::from_secs(10)).unwrap();
        assert!(matches!(event, Event::Downloaded(Err(_))), "{event:?}");
        assert!(format!("{w:?}").contains("busy: false"));
    }

    #[test]
    fn a_test_build_never_reaches_the_network() {
        const { assert!(crate::folders::TEST_SANDBOX) };
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join("x");
        let fetchers: [Arc<dyn Fetcher + Sync>; 3] =
            [default_fetcher(), Arc::new(Curl), Arc::new(NoNetwork)];
        for fetcher in fetchers {
            assert_eq!(
                fetcher.text(LATEST_RELEASE_API),
                Err(NO_NETWORK_IN_TESTS.into())
            );
            assert_eq!(fetcher.download(EXE, &to), Err(NO_NETWORK_IN_TESTS.into()));
        }
        assert!(!to.exists());
        let mut w = Worker::shared(default_fetcher());
        w.start_check(Version(0, 3, 0));
        let event = w.wait(Duration::from_secs(10)).unwrap();
        assert_eq!(event, Event::Checked(Err(NO_NETWORK_IN_TESTS.into())));
    }

    fn args_of(url: &str, limits: Limits) -> Vec<String> {
        let c = Curl::command(url, limits);
        let root = std::env::var_os("SystemRoot");
        assert_eq!(
            c.get_program(),
            curl_program(root.as_deref(), Path::is_file).as_os_str()
        );
        c.get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn curl_is_asked_for_the_url_with_a_time_limit_and_a_bad_installer_is_reported() {
        let args = args_of("https://example.invalid/x", TEXT_LIMITS);
        assert_eq!(
            args.last().map(String::as_str),
            Some("https://example.invalid/x")
        );
        for flag in ["--fail", "--location", "--max-time", "30"] {
            assert!(args.iter().any(|a| a == flag), "{flag} in {args:?}");
        }
        let dir = tempfile::tempdir().unwrap();
        assert!(launch_installer(&dir.path().join("missing-Setup.exe")).is_err());
    }

    #[test]
    fn the_curl_command_is_exactly_the_hardened_list() {
        let ua = concat!("lumap/", env!("CARGO_PKG_VERSION"));
        let expect = |max_seconds: &str, max_bytes: &str, url: &str| -> Vec<String> {
            [
                "-q",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--max-redirs",
                "5",
                "--connect-timeout",
                "30",
                "--max-time",
                max_seconds,
                "--max-filesize",
                max_bytes,
                "--user-agent",
                ua,
                "--header",
                "Accept: application/vnd.github+json",
                "--",
                url,
            ]
            .map(String::from)
            .into()
        };
        assert_eq!(
            args_of(LATEST_RELEASE_API, TEXT_LIMITS),
            expect("30", "4194304", LATEST_RELEASE_API)
        );
        assert_eq!(
            args_of(EXE, INSTALLER_LIMITS),
            expect("1800", "1073741824", EXE)
        );
        assert_eq!(
            curl_args(EXE, INSTALLER_LIMITS),
            args_of(EXE, INSTALLER_LIMITS)
        );
    }

    #[test]
    fn curl_reads_no_config_and_never_leaves_https() {
        for limits in [TEXT_LIMITS, INSTALLER_LIMITS] {
            let args = args_of(EXE, limits);
            assert_eq!(args[0], "-q", "curl honours -q only as the first argument");
            for pair in [["--proto", "=https"], ["--proto-redir", "=https"]] {
                assert!(args.windows(2).any(|w| w == pair), "{pair:?} in {args:?}");
            }
            for never in [
                "-k",
                "--insecure",
                "--user",
                "-u",
                "--netrc",
                "-n",
                "--netrc-optional",
                "--config",
                "-K",
                "--cookie",
                "-b",
            ] {
                assert!(!args.iter().any(|a| a == never), "{never} in {args:?}");
            }
        }
    }

    #[test]
    fn a_download_that_climbs_out_of_the_repository_fetches_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        let climbing = "https://github.com/tochi-mba/lumap/releases/download/../../../evil/x/releases/download/v0.4.0/lumap-Setup-0.4.0.exe";
        fake.files
            .lock()
            .unwrap()
            .insert(climbing.into(), b"evil".to_vec());
        fake.texts.lock().unwrap().insert(
            format!("{climbing}.sha256"),
            Ok(format!("{}  lumap-Setup-0.4.0.exe", sha256_hex(b"evil"))),
        );
        for p in [
            Pending {
                installer_url: climbing.into(),
                ..pending()
            },
            Pending {
                installer_url: climbing.into(),
                checksum_url: format!("{climbing}.sha256"),
                ..pending()
            },
            Pending {
                checksum_url: format!("{climbing}.sha256"),
                ..pending()
            },
        ] {
            let err = download_for(&fake, &p, dir.path(), Some(Version(0, 3, 0))).unwrap_err();
            assert!(err.contains("not hosted"), "{err}");
        }
        assert_eq!(*fake.downloads.lock().unwrap(), 0);
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe").exists());
    }

    #[test]
    fn download_refuses_file_whose_size_does_not_match_offer() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        let short = b"installe".to_vec();
        fake.files.lock().unwrap().insert(EXE.into(), short.clone());
        fake.texts.lock().unwrap().insert(
            SHA.into(),
            Ok(format!("{}  lumap-Setup-0.4.0.exe\n", sha256_hex(&short))),
        );
        let sized = Pending {
            size: 9,
            ..pending()
        };
        let err = download_for(&fake, &sized, dir.path(), Some(Version(0, 3, 0))).unwrap_err();
        assert!(err.contains("did not arrive whole"), "{err}");
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe").exists());
        assert!(!dir.path().join("lumap-Setup-0.4.0.exe.part").exists());
    }

    #[test]
    fn download_refuses_downgrade_or_same_version() {
        let dir = tempfile::tempdir().unwrap();
        let fake = Fake::default();
        for current in [Version(0, 4, 0), Version(0, 5, 0)] {
            let err = download_for(&fake, &pending(), dir.path(), Some(current)).unwrap_err();
            assert!(err.contains("older than the lumap you have"), "{err}");
        }
        let unparsed = Pending {
            version: String::new(),
            ..pending()
        };
        let err = download_for(&fake, &unparsed, dir.path(), Some(Version(0, 1, 0))).unwrap_err();
        assert!(err.contains("older than the lumap you have"), "{err}");
        assert_eq!(*fake.downloads.lock().unwrap(), 0);
    }

    #[test]
    fn the_curl_windows_ships_is_run_when_it_is_there_and_the_path_is_searched_otherwise() {
        let root = OsStr::new("C:/Windows");
        let shipped = Path::new("C:/Windows").join("System32").join("curl.exe");
        assert_eq!(curl_program(Some(root), |p| p == shipped), shipped);
        assert_eq!(curl_program(Some(root), |_| false), PathBuf::from("curl"));
        assert_eq!(
            curl_program(None, |p| p == Path::new("/usr/bin/curl")),
            PathBuf::from("/usr/bin/curl")
        );
        assert_eq!(curl_program(None, |_| false), PathBuf::from("curl"));
    }

    #[test]
    fn curl_command_strips_tls_override_env_vars() {
        let c = Curl::command(LATEST_RELEASE_API, TEXT_LIMITS);
        let envs: Vec<_> = c.get_envs().collect();
        for key in [
            "CURL_CA_BUNDLE",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
            "SSLKEYLOGFILE",
        ] {
            assert!(
                envs.iter()
                    .any(|(k, v)| *k == OsStr::new(key) && v.is_none()),
                "missing env_remove({key})"
            );
        }
    }
}
