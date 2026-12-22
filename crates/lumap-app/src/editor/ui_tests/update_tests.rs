//! The update banner and the update settings, driven through the real UI. The updater never
//! touches the network here: a test build's updater fetches with a fetcher that refuses
//! everything, and the test that checks for updates gives it a fake that answers like GitHub.

use super::*;
use crate::editor::Editor;
use crate::update::flow::{Mode, Pending, Stage, UpdateSettings};
use crate::update::offer::{Version, LATEST_RELEASE_API};
use crate::update::worker::{Fetcher, NO_NETWORK_IN_TESTS};
use crate::update::Updater;
use egui_kittest::kittest::Queryable;
use lumap_core::project::demo_project;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Answers like GitHub with lumap 0.9.0 as the latest release, and counts what it was asked.
#[derive(Default)]
struct FakeGitHub {
    asked: AtomicU32,
}

impl Fetcher for FakeGitHub {
    fn text(&self, url: &str) -> Result<String, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        if url != LATEST_RELEASE_API {
            return Err(format!("404 {url}"));
        }
        let at = "https://github.com/tochi-mba/lumap/releases/download/v0.9.0";
        Ok(format!(
            r#"{{"tag_name":"v0.9.0","assets":[{{"name":"lumap-Setup-0.9.0.exe","browser_download_url":"{at}/lumap-Setup-0.9.0.exe","size":52428800}},{{"name":"lumap-Setup-0.9.0.exe.sha256","browser_download_url":"{at}/lumap-Setup-0.9.0.exe.sha256"}}]}}"#
        ))
    }

    fn download(&self, url: &str, _to: &Path) -> Result<(), String> {
        Err(format!("this test downloads nothing: {url}"))
    }
}

/// Shares one fake between the updater's thread and the test.
struct Shared(Arc<FakeGitHub>);

impl Fetcher for Shared {
    fn text(&self, url: &str) -> Result<String, String> {
        self.0.text(url)
    }

    fn download(&self, url: &str, to: &Path) -> Result<(), String> {
        self.0.download(url, to)
    }
}

fn pending(stage: Stage) -> Pending {
    Pending {
        version: "0.9.0".into(),
        installer_name: "lumap-Setup-0.9.0.exe".into(),
        installer_url: "https://github.com/tochi-mba/lumap/releases/download/v0.9.0/lumap-Setup-0.9.0.exe".into(),
        checksum_url: "https://github.com/tochi-mba/lumap/releases/download/v0.9.0/lumap-Setup-0.9.0.exe.sha256".into(),
        size: 50 * 1_048_576,
        stage,
        ..Pending::default()
    }
}

#[test]
fn an_available_update_is_offered_in_the_status_bar_and_later_skip_work() {
    let _settings = settings_guard();
    let _dir = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(h.query_by_label("lumap 0.9.0 (50 MB)").is_none());

    h.state_mut().settings.update = UpdateSettings {
        pending: Some(pending(Stage::Available)),
        ..UpdateSettings::default()
    };
    settle(&mut h);
    h.get_by_label("lumap 0.9.0 (50 MB)");
    h.get_by_label("Download");

    click(&mut h, "Later");
    assert!(
        h.query_by_label("lumap 0.9.0 (50 MB)").is_none(),
        "Later hides the offer"
    );
    assert!(h.state().settings.update.quiet_until.is_some());

    h.state_mut().settings.update.quiet_until = None;
    settle(&mut h);
    click(&mut h, "Skip");
    assert!(h.state().settings.update.pending.is_none());
    assert_eq!(h.state().settings.update.skipped.as_deref(), Some("0.9.0"));
    assert!(h.query_by_label("Skip").is_none());
}

#[test]
fn a_ready_update_offers_install_and_a_download_shows_progress_text() {
    let _settings = settings_guard();
    let _dir = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.update.pending = Some(pending(Stage::Ready));
    settle(&mut h);
    h.get_by_label("lumap 0.9.0 is ready");
    h.get_by_label("Install and restart");

    h.state_mut().settings.update.pending = Some(pending(Stage::Downloading));
    settle(&mut h);
    h.get_by_label("Downloading lumap 0.9.0 (50 MB)");
    assert!(h.query_by_label("Install and restart").is_none());

    // Show mode keeps the banner away whatever the state.
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);
    assert!(h
        .query_by_label("Downloading lumap 0.9.0 (50 MB)")
        .is_none());
}

#[test]
fn the_update_mode_is_chosen_in_the_show_inspector_and_saved() {
    let _settings = settings_guard();
    let dir = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    assert_eq!(h.state().settings.update.mode, Mode::Download);
    menu(&mut h, "Menu", "Settings…");
    h.get_by_role_and_label(Role::ComboBox, "Updates")
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Updates").click();
    settle(&mut h);
    click(&mut h, "Notify only");
    assert_eq!(h.state().settings.update.mode, Mode::Notify);
    h.get_by_role_and_label(Role::ComboBox, "Updates").click();
    settle(&mut h);
    click(&mut h, "Off (manual only)");
    assert_eq!(h.state().settings.update.mode, Mode::Off);
    let saved = crate::settings::Settings::load_from(&dir.join("settings.toml")).unwrap();
    assert_eq!(saved.update.mode, Mode::Off);

    // The app's own updater fetches nothing in a test build.
    assert_eq!(
        crate::update::worker::default_fetcher().text(LATEST_RELEASE_API),
        Err(NO_NETWORK_IN_TESTS.into())
    );
    // Put in a GitHub that answers, for a release build of 0.1.0 launched just now: a click
    // checks even inside the startup delay.
    let github = Arc::new(FakeGitHub::default());
    h.state_mut().updater = Updater::with(
        Shared(Arc::clone(&github)),
        dir.join("updates"),
        Some(Version(0, 1, 0)),
        Instant::now(),
    );
    click(&mut h, "Check for updates");
    // The stand-in answers at once, so the answer may already be in by the end of the click.
    let said = h.state().editor.status.clone();
    assert!(
        said.starts_with("Checking for a newer lumap") || said == "lumap 0.9.0 is available.",
        "{said}"
    );
    for _ in 0..200 {
        if h.state().editor.status == "lumap 0.9.0 is available." {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    assert_eq!(h.state().editor.status, "lumap 0.9.0 is available.");
    assert_eq!(
        github.asked.load(Ordering::SeqCst),
        1,
        "one check, one question"
    );
    let pending = h.state().settings.update.pending.clone().unwrap();
    assert_eq!(pending.version, "0.9.0");
    assert_eq!(
        pending.stage,
        Stage::Available,
        "with updates off nothing downloads by itself"
    );
}

#[test]
fn install_and_restart_waits_for_the_projector_and_the_show_and_says_why() {
    use crate::update::flow::{INSTALL_WAITS_FOR_OUTPUTS, INSTALL_WAITS_FOR_SHOW};
    use egui_kittest::kittest::NodeT;
    let _settings = settings_guard();
    let _dir = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().settings.update.pending = Some(pending(Stage::Ready));
    h.state_mut().editor.open_outputs.push("left".into());
    h.state_mut().panels.settings_open = true;
    settle(&mut h);

    // With a projector window open the status bar offers nothing; the settings grey the
    // button out and say why when the pointer rests on it.
    assert_eq!(h.query_all_by_label("Install and restart").count(), 1);
    h.get_by_label("Install and restart").scroll_to_me();
    h.run_steps(20);
    assert!(h
        .get_by_label("Install and restart")
        .accesskit_node()
        .is_disabled());
    assert_eq!(h.query_all_by_label(INSTALL_WAITS_FOR_OUTPUTS).count(), 0);
    h.get_by_label("Install and restart").hover();
    h.run_steps(6);
    assert!(h.query_all_by_label(INSTALL_WAITS_FOR_OUTPUTS).count() >= 1);
    h.get_by_label("Install and restart").click();
    settle(&mut h);
    assert!(!h.state().updater.closing);
    assert_eq!(
        h.state().settings.update.pending.as_ref().unwrap().stage,
        Stage::Ready
    );

    // The way every install goes in (after the save prompt, if any) refuses too: a projector
    // opened or a show started while the prompt was up still stops it.
    h.state_mut().editor.dirty = false;
    h.state_mut().request(crate::editor::Pending::InstallUpdate);
    assert_eq!(h.state().editor.status, INSTALL_WAITS_FOR_OUTPUTS);
    assert!(!h.state().updater.closing);
    assert!(!h.state().close_confirmed);

    h.state_mut().editor.open_outputs.clear();
    h.state_mut().editor.show_mode = true;
    h.state_mut().request(crate::editor::Pending::InstallUpdate);
    assert_eq!(h.state().editor.status, INSTALL_WAITS_FOR_SHOW);
    assert!(!h.state().updater.closing);
    assert!(!h.state().close_confirmed);
    assert_eq!(
        h.state().settings.update.pending.as_ref().unwrap().stage,
        Stage::Ready
    );

    // Show over, projector closed: the status bar offers it again and the settings button
    // can be clicked.
    h.state_mut().editor.show_mode = false;
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    let buttons: Vec<_> = h.query_all_by_label("Install and restart").collect();
    assert_eq!(buttons.len(), 2, "the status bar's and the settings'");
    assert!(buttons.iter().all(|b| !b.accesskit_node().is_disabled()));
}

#[test]
fn the_portable_copy_offers_the_new_zip_and_no_install_button() {
    use crate::update::flow::{CopyKind, PORTABLE_UPDATE};
    let _settings = settings_guard();
    let dir = config_dir();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().updater = Updater::with(
        Shared(Arc::new(FakeGitHub::default())),
        dir.join("updates"),
        Some(Version(0, 1, 0)),
        Instant::now(),
    )
    .on(CopyKind::Portable);
    // Ready, as an installed lumap sharing these settings may have left it.
    h.state_mut().settings.update.pending = Some(pending(Stage::Ready));
    settle(&mut h);
    h.get_by_label("lumap 0.9.0");
    h.get_by_label("Get the new zip");
    assert!(h.query_by_label("Install and restart").is_none());
    h.get_by_label("lumap 0.9.0").hover();
    h.run_steps(6);
    assert!(h.query_all_by_label(PORTABLE_UPDATE).count() >= 1);

    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    assert!(h.query_all_by_label(PORTABLE_UPDATE).count() >= 1);
    assert_eq!(
        h.query_all_by_label("Get the new zip").count(),
        2,
        "the status bar's and the settings'"
    );
    assert!(h.query_by_label("Install and restart").is_none());

    // The way every install goes in refuses too.
    h.state_mut().panels.settings_open = false;
    h.state_mut().editor.dirty = false;
    h.state_mut().request(crate::editor::Pending::InstallUpdate);
    assert_eq!(h.state().editor.status, PORTABLE_UPDATE);
    assert!(!h.state().close_confirmed);

    settle(&mut h);
    click(&mut h, "Skip");
    assert!(h.query_by_label("Get the new zip").is_none());
}
