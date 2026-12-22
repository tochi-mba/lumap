//! A show that will not open when lumap starts: the window opens on the welcome page with a
//! card that names the file, says why, and offers what is left of the show. Started the way
//! `run` starts lumap: `first_show`, then `welcome`.

use super::*;
use crate::editor::opening::{self, NotOpened};
use crate::editor::panels::start;
use crate::settings::Settings;
use lumap_session::versions::{self, Store, Why};
use std::path::Path;

const NOT_A_SHOW: &str = "this is [not a show";

/// lumap started with the show at `path`, as a double-click starts it, or as `lumap show` does.
fn started(path: &Path, show: bool) -> Harness<'static, LumapApp> {
    let launch = launch(path, show);
    let settings = Settings::default();
    let (editor, trouble) = opening::first_show(&launch, &settings);
    let launch_for_app = opening::launch_with(&launch, &editor, trouble.as_ref(), &settings);
    let failed = trouble.is_some();
    assert_eq!(launch_for_app.show, show && !failed);
    assert_eq!(launch_for_app.start_up, show && !failed);
    let mut app = app(editor);
    app.welcome(&launch_for_app, trouble);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    h
}

/// How lumap is started with the show at `path`.
fn launch(path: &Path, show: bool) -> Launch {
    Launch {
        project: Some(path.to_path_buf()),
        new_show: false,
        open_show: false,
        check_updates: false,
        osc_port: Some(0),
        show,
        restart_on_stall: None,
        remote_port: None,
        lab: None,
        resumed: None,
        start_up: show,
    }
}

/// A folder with a show file called Birthday that holds `text`, or no file at all.
fn birthday(text: Option<&str>) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("Birthday.lumap.toml");
    if let Some(text) = text {
        std::fs::write(&path, text).unwrap();
    }
    (dir, path)
}

fn card(h: &Harness<'static, LumapApp>) -> NotOpened {
    h.state().not_opened.clone().unwrap()
}

/// The card is on the welcome page, names the file and says `why`.
fn says(h: &Harness<'static, LumapApp>, why: &str) {
    assert!(h.state().panels.home, "the welcome page is up");
    h.get_by_label(start::not_opened::TITLE);
    h.get_by_label("lumap could not open Birthday.lumap.toml.");
    h.get_by_label(why);
    h.get_by_label(start::not_opened::UNCHANGED);
    // The welcome page is all there under it.
    h.get_by_label(start::PATHS[2]);
}

#[test]
fn a_file_that_is_not_a_show_opens_the_welcome_page_with_the_card_and_another_can_be_chosen() {
    let _settings = settings_guard();
    let (dir, path) = birthday(Some(NOT_A_SHOW));
    let mut h = started(&path, false);
    says(
        &h,
        "The file is damaged: something in it is not written the way lumap writes it.",
    );
    // Nothing is offered that is not there.
    assert!(h.query_by_label_contains("Open the autosave").is_none());
    assert!(h
        .query_by_label_contains("Open the earlier version")
        .is_none());
    // The first way out has the keyboard.
    assert!(h
        .get_by_label(start::not_opened::ANOTHER)
        .accesskit_node()
        .is_focused());
    // For an expert: the parser's own words, with where the file is.
    click(&mut h, start::not_opened::DETAILS);
    let details = card(&h).details;
    assert!(details.contains("parse error") && details.contains("Birthday.lumap.toml"));
    h.get_by_label(details.as_str());
    h.get_by_label(start::not_opened::COPY);

    let good = dir.path().join("Good.lumap.toml");
    let mut show = demo_project();
    show.name = "Good".into();
    show.save(&good).unwrap();
    h.state_mut().panels.dialogs = Box::new(FakeDialogs {
        project: Some(good.clone()),
        ..FakeDialogs::default()
    });
    click(&mut h, start::not_opened::ANOTHER);
    settle(&mut h);
    assert_eq!(h.state().editor.path.as_ref(), Some(&good));
    assert_eq!(h.state().not_opened, None);
    assert!(!h.state().panels.home);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NOT_A_SHOW);
}

#[test]
fn a_show_from_a_newer_lumap_says_to_update_and_a_new_show_can_be_started() {
    let _settings = settings_guard();
    let newer = format!(
        "schema_version = {}\n",
        lumap_core::project::SCHEMA_VERSION + 1
    );
    let (_dir, path) = birthday(Some(&newer));
    let mut h = started(&path, false);
    says(
        &h,
        "This show was made with a newer lumap. Update lumap to open it.",
    );
    click(&mut h, start::not_opened::NEW);
    settle(&mut h);
    assert_eq!(h.state().not_opened, None);
    assert!(h.state().editor.path.is_none());
    assert!(h.state().editor.project.surfaces.is_empty());
    assert!(h.query_by_label(start::not_opened::TITLE).is_none());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), newer);
}

#[test]
fn a_file_that_is_not_there_says_so_and_escape_puts_the_card_away() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(None);
    let mut h = started(&path, false);
    says(
        &h,
        "The file is not there any more. It may have been moved or its drive unplugged.",
    );
    // A sheet over the card takes Escape first.
    h.state_mut().panels.help = true;
    settle(&mut h);
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(!h.state().panels.help);
    assert!(h.state().not_opened.is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert_eq!(h.state().not_opened, None);
    assert!(h.query_by_label(start::not_opened::TITLE).is_none());
    assert!(h.state().panels.home, "the welcome page stays");
    assert!(!path.exists());

    // The button does the same.
    let mut h = started(&path, false);
    click(&mut h, start::not_opened::CLOSE);
    settle(&mut h);
    assert_eq!(h.state().not_opened, None);
    assert!(h.state().panels.home);
}

#[test]
fn the_autosave_of_a_damaged_show_is_offered_and_opens_without_touching_the_file() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let mut kept = demo_project();
    kept.name = "From the autosave".into();
    let auto = crate::autosave::autosave_path(&path);
    crate::autosave::write(&kept, &auto, &crate::autosave::writer_id()).unwrap();
    let mut h = started(&path, false);
    says(
        &h,
        "The file is damaged: something in it is not written the way lumap writes it.",
    );
    let button = card(&h).autosave_button().unwrap();
    assert!(
        button.starts_with("Open the autosave from today "),
        "{button}"
    );
    assert!(h
        .get_by_label(button.as_str())
        .accesskit_node()
        .is_focused());
    click(&mut h, &button);
    settle(&mut h);
    let editor = &h.state().editor;
    assert_eq!(editor.project.name, "From the autosave");
    assert_eq!(editor.path.as_ref(), Some(&path));
    assert!(editor.dirty, "not saved yet: the file is as it was");
    assert!(editor.status.contains("This is the autosave from today"));
    assert!(editor
        .status
        .contains("Birthday.lumap.toml was not changed"));
    assert!(!h.state().panels.home);
    assert_eq!(h.state().not_opened, None);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NOT_A_SHOW);
    assert!(auto.exists(), "still the only copy until the show is saved");

    // Quitting without saving keeps it: the file itself still does not open.
    h.state_mut().request(Pending::Close);
    settle(&mut h);
    click(&mut h, "Quit without saving");
    assert!(h.state().close_confirmed);
    assert!(auto.exists());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NOT_A_SHOW);
}

#[test]
fn a_safety_copy_opened_while_the_folder_is_away_is_kept_in_a_new_file_beside_it() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let stick = dir.path().join("stick");
    let path = stick.join("Birthday.lumap.toml");
    demo_project().save(&path).unwrap();
    let copy = crate::autosave::fallback_path(&path).unwrap();
    let mut kept = demo_project();
    kept.name = "From the safety copy".into();
    crate::autosave::write(&kept, &copy, &crate::autosave::writer_id()).unwrap();
    let bytes = std::fs::read(&copy).unwrap();
    std::fs::rename(&stick, dir.path().join("unplugged")).unwrap();

    let mut h = started(&path, false);
    let button = card(&h).autosave_button().unwrap();
    click(&mut h, &button);
    settle(&mut h);
    let editor = &mut h.state_mut().editor;
    assert_eq!(editor.project.name, "From the safety copy");
    assert!(editor.edit(|p| p.name = "Edited since".into()));
    let later = std::time::Instant::now() + std::time::Duration::from_mins(1);
    assert!(editor.maybe_autosave(later));
    settle(&mut h);
    // On the screen, with the folder's name.
    let said = h.state().panels.error.clone().unwrap();
    assert!(said.contains(crate::autosave::FALLBACK_DIR), "{said}");
    let new = crate::autosave::safety_copies(&path).nth(1).unwrap();
    assert_eq!(
        lumap_core::project::Project::load(&new).unwrap().name,
        "Edited since"
    );
    assert_eq!(std::fs::read(&copy).unwrap(), bytes);
    assert!(!stick.exists());
}

#[test]
fn an_earlier_version_of_a_damaged_show_is_offered_and_opens_without_touching_the_file() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let mut old = demo_project();
    old.name = "As it was".into();
    Store::of(&path)
        .keep(&old.to_toml().unwrap(), versions::now_secs(), Why::Saved)
        .unwrap()
        .unwrap();
    let mut h = started(&path, false);
    let button = card(&h).earlier_button().unwrap();
    assert!(
        button.starts_with("Open the earlier version from today "),
        "{button}"
    );
    assert!(h.query_by_label_contains("Open the autosave").is_none());
    click(&mut h, &button);
    settle(&mut h);
    let editor = &h.state().editor;
    assert_eq!(editor.project.name, "As it was");
    assert_eq!(editor.path.as_ref(), Some(&path));
    assert!(editor.dirty);
    assert!(editor.status.contains("This is the show as it was today"));
    assert!(!h.state().panels.home);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), NOT_A_SHOW);
}

#[test]
fn started_for_a_show_nothing_goes_live_and_no_projector_window_opens() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let h = started(&path, true);
    says(
        &h,
        "The file is damaged: something in it is not written the way lumap writes it.",
    );
    let editor = &h.state().editor;
    assert!(!editor.show_mode, "nothing goes live");
    assert!(editor.open_outputs.is_empty(), "the projectors stay dark");
}

#[test]
fn a_restart_in_the_middle_of_a_show_that_no_longer_opens_puts_nothing_on_the_wall() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let mut again = launch(&path, true);
    again.start_up = false;
    again.resumed = Some(crate::editor::Resumed {
        windows: vec!["left".into()],
        show: true,
        ..crate::editor::Resumed::default()
    });
    let settings = Settings::default();
    let (editor, trouble) = opening::first_show(&again, &settings);
    assert!(trouble.is_some());
    let launch_for_app = opening::launch_with(&again, &editor, trouble.as_ref(), &settings);
    // As `run` makes the app: this is where a restart goes live.
    let app = LumapApp::new(
        editor,
        &launch_for_app,
        monitors(),
        wgpu::TextureFormat::Rgba8Unorm,
    );
    assert!(!app.editor.show_mode, "the demo must not go live");
    assert!(app.editor.open_outputs.is_empty());
}

#[test]
fn the_unsaved_work_of_a_show_the_file_held_before_is_not_offered_as_this_shows() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let aside = crate::autosave::replaced_path(&path, 1);
    demo_project().save(&aside).unwrap();
    let h = started(&path, false);
    assert_eq!(card(&h).autosave, None);
    assert!(aside.exists());
}

#[test]
fn a_show_that_will_not_open_from_inside_lumap_says_why_and_what_to_do() {
    let _settings = settings_guard();
    let (_dir, path) = birthday(Some(NOT_A_SHOW));
    let mut h = harness(Editor::new(demo_project(), None));
    assert!(!h.state_mut().perform(Pending::Open(path.clone())));
    settle(&mut h);
    let said = h.state().panels.error.clone().unwrap();
    assert!(
        said.starts_with(
            "lumap could not open Birthday.lumap.toml. The file is damaged: something in it is \
             not written the way lumap writes it. The file was not changed."
        ),
        "{said}"
    );
    assert!(said.contains("\n\nDetails: ") && said.contains("parse error"));
    assert_eq!(h.state().editor.project.name, demo_project().name);
}
