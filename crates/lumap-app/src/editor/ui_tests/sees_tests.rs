//! Whether a camera sees the wall, through the real UI: what its card says, and what a scan
//! asks first. The judging itself is tested in `lumap-vision` and the run in `lumap-session`.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::sees::{ANYWAY, NOT_MEANT, SKIP, TITLE};
use crate::editor::panels::Actions;
use crate::editor::scan::Kind;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, LooksAt};
use lumap_sources::live_input::camera::FakeCamera;
use std::sync::Arc;
use std::time::Instant;

/// The editor with one camera called `name` that shows a grey room.
fn with_camera(name: &str) -> Harness<'static, LumapApp> {
    let camera = Arc::new(FakeCamera::solid(name, 64, 36, [40, 40, 40, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    let app = h.state_mut();
    app.camera = listed(CameraHub::new(camera as Arc<_>));
    app.editor.project.camera.device = name.into();
    app.settings.prove_camera = true;
    h
}

fn scan(h: &mut Harness<'static, LumapApp>) {
    let actions = Actions {
        scan: Some((Kind::Full, Some("left".into()))),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    h.run_steps(3);
}

#[test]
fn a_scan_checks_the_camera_first_and_can_be_told_not_to() {
    let _settings = settings_guard();
    let mut h = with_camera("Camera to prove (ui test)");
    scan(&mut h);
    assert!(h.query_by_label(TITLE).is_some());
    assert!(h.state().scan_session().is_none(), "the scan waits");
    picture_tests::picture(&mut h, "sees the wall 2 the check before a scan", &[]);
    assert!(h.state().optical_scan_active(), "the wall is in use");
    let on = |h: &Harness<'static, LumapApp>| h.state().editor.scan_pattern.clone();
    assert_eq!(on(&h).map(|(id, _)| id).as_deref(), Some("left"));

    click(&mut h, SKIP);
    assert!(h.query_by_label(TITLE).is_none());
    assert!(h.state().scan_session().is_some());
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");

    // Stopping the check stops the scan that waited for it.
    scan(&mut h);
    click(&mut h, "Stop the check");
    assert!(h.state().scan_session().is_none());
    assert!(on(&h).is_none());
    assert!(!h.state().optical_scan_active());
}

#[test]
fn a_camera_that_watches_the_room_is_never_scanned_with_by_mistake() {
    let _settings = settings_guard();
    let name = "Camera for the sofa (ui test)";
    let mut h = with_camera(name);
    let setup = &mut h.state_mut().editor.project.camera;
    setup.set_looks_at(name, LooksAt::People);
    scan(&mut h);
    let ask = "This camera watches the room. Turn it to the wall to scan.";
    assert!(h.query_by_label(ask).is_some());
    click(&mut h, "Not now");
    assert!(h.query_by_label(ask).is_none());
    assert!(h.state().scan_session().is_none());

    scan(&mut h);
    click(&mut h, "It looks at the wall now");
    let looks_at = |h: &Harness<'static, LumapApp>| h.state().editor.project.camera.looks_at(name);
    assert_eq!(looks_at(&h), LooksAt::Wall);
    assert!(h.query_by_label(SKIP).is_some(), "it is checked now");
    click(&mut h, "Stop the check");
}

#[test]
fn a_camera_that_sees_nothing_stops_the_scan_until_somebody_decides() {
    let _settings = settings_guard();
    let name = "Camera that sees nothing (ui test)";
    let mut h = with_camera(name);
    scan(&mut h);
    h.state_mut().stop_sight();
    h.state_mut().panels.sees.ask =
        Some(crate::editor::panels::steps::sees::SeesAsk::Unseen(vec![
            "left".into(),
        ]));
    h.run_steps(3);
    let unseen = "The camera does not see the projector \"left\".";
    assert!(h.query_by_label(unseen).is_some());
    picture_tests::picture(&mut h, "sees the wall 3 the camera sees nothing", &[]);
    click(&mut h, "Check again");
    assert!(h.query_by_label(SKIP).is_some());
    h.state_mut().stop_sight();
    h.state_mut().panels.sees.ask =
        Some(crate::editor::panels::steps::sees::SeesAsk::Unseen(vec![
            "left".into(),
        ]));
    h.run_steps(3);
    assert!(h.query_by_label(NOT_MEANT).is_some());
    click(&mut h, ANYWAY);
    assert!(h.state().scan_session().is_some());
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
}

#[test]
fn the_camera_card_says_whether_it_sees_the_wall_and_checks_it() {
    let _settings = settings_guard();
    let name = "Camera with a card (ui test)";
    let mut h = with_camera(name);
    workspace(&mut h, "Rig");
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Check what the camera sees").is_some()
    }));
    assert!(h.query_by_label("Sees the wall: not checked").is_some());
    picture_tests::picture(&mut h, "sees the wall 1 on the camera card", &[]);
    let actions = Actions {
        check_sees: Some(name.into()),
        ..Default::default()
    };
    h.state_mut().run_scan_action(&actions, Instant::now());
    h.run_steps(3);
    // In the demo show no projector is on a display: there is nothing to look for.
    if h.state().editor.scan_pattern.is_none() {
        let said = h.state().panels.error.clone().unwrap();
        assert!(said.contains("No projector is on a display"), "{said}");
    }
    h.state_mut().stop_sight();
    h.state_mut().panels.error = None;

    let setup = &mut h.state_mut().editor.project.camera;
    setup.set_looks_at(name, LooksAt::Desk);
    h.run_steps(3);
    assert!(h.query_by_label("Watches the desk").is_some());
    assert!(h.query_by_label("Check what the camera sees").is_none());
}
