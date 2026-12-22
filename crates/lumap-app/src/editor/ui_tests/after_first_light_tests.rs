//! What comes after first light: the last page says how to see the show again and that is true,
//! and the welcome page's and the error's buttons go where they say.

use super::*;
use crate::editor::camera::fakes::listed;
use crate::editor::camera::CameraHub;
use crate::editor::canvas::CanvasView;
use crate::editor::panels::first_light::words::{KEEP, NO_CAMERA, START};
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::start::{CONTINUE_LAST_NIGHT_BUTTON, START_FRESH_INSTEAD};
use crate::recover::{LastNight, LastWorkspace};
use crate::settings::Settings;
use lumap_core::project::Project;
use lumap_sources::live_input::camera::FakeRig;
use std::sync::Arc;

/// The welcome page over `project`, on a computer without a camera and with `displays` displays.
fn welcome(project: Project, displays: usize, settings: Settings) -> Harness<'static, LumapApp> {
    let mut app = app(Editor::new(project, None));
    app.monitors.truncate(displays);
    if let Some(projector) = app.monitors.get_mut(1) {
        // Its window is drawn inside this one here: a small one covers no button.
        (projector.width, projector.height) = (320, 180);
    }
    app.camera = listed(CameraHub::new(Arc::new(FakeRig::new(Vec::new())) as Arc<_>));
    app.settings = settings;
    app.settings.prove_camera = false;
    app.panels.saved_mappings.clear();
    app.panels.home = true;
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1280.0, 620.0))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(4);
    h
}

#[test]
fn the_last_page_says_how_to_see_it_tomorrow_and_that_lights_the_wall() {
    let _settings = settings_guard();
    let mut h = welcome(demo_project(), 2, Settings::default());
    for label in [START, "Yes, it glows", NO_CAMERA, "It fits", KEEP] {
        click(&mut h, label);
    }
    let said = format!("Tomorrow, open lumap and press {CONTINUE_LAST_NIGHT_BUTTON}.");
    assert!(h.query_by_label_contains(&said).is_some());
    assert!(h
        .query_by_label_contains("It plays while lumap is open.")
        .is_some());
    let file = h.state().editor.path.clone().unwrap();
    // What closing the window writes.
    h.state_mut().record_last_night(true);
    drop(h);

    let mut h = welcome(demo_project(), 2, Settings::default());
    assert!(h.state().editor.open_outputs.is_empty());
    click(&mut h, CONTINUE_LAST_NIGHT_BUTTON);
    assert_eq!(h.state().editor.path.as_ref(), Some(&file));
    assert_eq!(h.state().editor.open_outputs, ["projector-1"]);
    assert!(!h.state().editor.show_mode);
    crate::recover::clear_last_night();
}

#[test]
fn without_a_projector_the_last_page_names_recent_shows_and_no_wall() {
    let _settings = settings_guard();
    let mut h = welcome(demo_project(), 1, Settings::default());
    for label in [START, "I have no projector here", KEEP] {
        click(&mut h, label);
    }
    assert!(h
        .query_by_label_contains("Tomorrow, open lumap: it is under Recent shows.")
        .is_some());
    assert!(h.query_by_label_contains("It plays while").is_none());
    let file = h.state().editor.path.clone().unwrap();
    assert_eq!(h.state().settings.recent.first(), Some(&file));
}

#[test]
fn start_fresh_instead_is_still_chosen_after_a_restart() {
    let _settings = settings_guard();
    let dir = tempfile::tempdir().unwrap();
    let show = dir.path().join("friday.lumap.toml");
    demo_project().save(&show).unwrap();
    // Later than anything another test left on the disk.
    let saved_at = crate::recover::now_unix_secs() + 10_000;
    let night = |saved_at_unix| LastNight {
        path: Some(show.clone()),
        show_name: "Friday".into(),
        windows: Vec::new(),
        show_mode: false,
        ambient_enabled: false,
        master: 1.0,
        cue: None,
        cue_name: None,
        workspace: LastWorkspace::Design,
        saved_at_unix,
    };
    let settings = Settings {
        last_night: Some(night(saved_at)),
        ..Settings::default()
    };
    let mut h = welcome(demo_project(), 1, settings);
    assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_some());
    click(&mut h, START_FRESH_INSTEAD);
    assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_none());
    assert!(show.is_file(), "the show stays");
    drop(h);

    // Started again: the file on the disk is all that is left of it.
    let read = Settings::load();
    let mut h = welcome(demo_project(), 1, read);
    assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_none());
    // Another evening is offered.
    h.state_mut().settings.last_night = Some(night(saved_at + 1));
    settle(&mut h);
    assert!(h.query_by_label(CONTINUE_LAST_NIGHT_BUTTON).is_some());
    drop(h);
    Settings::default().save();
}

#[test]
fn scan_my_room_on_an_empty_show_asks_for_a_projector_and_then_offers_the_scan() {
    let _settings = settings_guard();
    let mut h = welcome(Project::default(), 1, Settings::default());
    click(&mut h, "Scan my room");
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    assert!(h.state().editor.status.contains("needs a projector"));
    click(&mut h, "Add a projector, to scan with it");
    assert_eq!(h.state().editor.project.outputs.len(), 1);
    assert!(h.state().scan.is_none(), "not by itself");
    assert!(h
        .query_by_label("Scan the room, now there is a projector")
        .is_some());
    assert!(h
        .query_by_label("Add a projector, to scan with it")
        .is_none());
}

#[test]
fn go_to_rig_on_a_camera_error_lands_on_the_camera_card() {
    let _settings = settings_guard();
    let mut h = welcome(demo_project(), 1, Settings::default());
    // There is no camera, so the scan the welcome page starts says so.
    click(&mut h, "Scan my room");
    let error = h.state().panels.error.clone().unwrap();
    assert!(
        error.contains("camera") && error.contains("in Rig"),
        "{error}"
    );
    let card = "Camera setup help";
    let window = h.ctx.content_rect();
    assert!(
        !window.contains_rect(h.get_by_label(card).rect()),
        "the card has to be below the fold for this to prove anything"
    );
    click(&mut h, "Go to Rig");
    h.run_steps(30);
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    assert!(h.state().panels.error.is_none());
    let there = h.get_by_label(card).rect();
    assert!(window.contains_rect(there), "{there:?}");
}

#[test]
fn go_to_rig_on_a_projector_error_opens_the_stage_from_the_welcome_page() {
    let _settings = settings_guard();
    let mut h = welcome(demo_project(), 1, Settings::default());
    h.state_mut()
        .editor
        .problem("Add a projector and a surface first, then pick a look.");
    settle(&mut h);
    click(&mut h, "Go to Rig");
    assert!(!h.state().panels.home);
    assert_eq!(h.state().panels.workspace, Workspace::Rig);
    assert_eq!(h.state().canvas.view, CanvasView::Stage);
}
