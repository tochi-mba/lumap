//! The camera through the real UI: it runs only while something on screen needs it, and opening
//! it never holds up a frame.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, Slow};
use crate::editor::camera::{CameraHub, CameraStatus};
use crate::editor::scan::Kind;
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::cammap::CamKey;
use lumap_core::midimap::MidiMode;
use lumap_core::project::{demo_project, Zone};
use lumap_sources::live_input::camera::FakeCamera;
use std::sync::Arc;
use std::time::Instant;

/// The picture on the Show step's Camera card.
const PICTURE: &str = "Camera picture with zones";
/// A button at the top of the Show step's Control panel, to scroll back to.
const TOP: &str = "Start remote";
/// The height of the short window below.
const SHORT: f32 = 420.0;

/// A camera for one test. Running cameras are shared by name across the whole process, so
/// each test names its own.
fn camera(name: &str) -> Arc<FakeCamera> {
    Arc::new(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]))
}

/// The editor on Show with `camera`, in a window too short for the whole Control panel: its
/// Camera card starts below the fold, the way it does on a laptop.
fn show_step(camera: &Arc<FakeCamera>) -> Harness<'static, LumapApp> {
    let mut app = app(Editor::new(demo_project(), None));
    app.camera = CameraHub::new(Arc::clone(camera) as Arc<_>);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, SHORT))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    step(&mut h, "4 Show");
    h
}

/// Scrolls the Control panel back to its top, taking the Camera card out of view.
fn scroll_away(h: &mut Harness<'static, LumapApp>) {
    h.get_by_label(TOP).scroll_to_me();
    h.run_steps(6);
    assert!(
        h.get_by_label(PICTURE).rect().top() > SHORT,
        "still in view"
    );
}

#[test]
fn the_show_step_leaves_the_camera_off_until_its_picture_is_in_view() {
    let _settings = settings_guard();
    let camera = camera("Camera of the show (ui test)");
    let mut h = show_step(&camera);
    // The Camera card is laid out, below the fold. Nothing can see its picture, the show has
    // no zones and nothing mapped to the camera: however long the step stays open, nothing
    // asks for the camera.
    assert!(h.get_by_label(PICTURE).rect().top() > SHORT, "in view");
    h.run_steps(10);
    assert_eq!(camera.opens(), 0, "an unseen card turned the camera on");
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert!(h.state().vision.is_none());

    // Scrolled into view, the picture asks for the camera, which starts a few frames later.
    h.get_by_label(PICTURE).scroll_to_me();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().panels.camera_frame.is_some()
    }));
    assert!(h.get_by_label(PICTURE).rect().top() < SHORT);
    assert!(matches!(h.state().camera.status(), CameraStatus::On { .. }));
    assert_eq!(camera.opens(), 1);

    // Scrolled away again, the camera goes off, and stays off.
    scroll_away(&mut h);
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert!(h.state().panels.camera_frame.is_none());
    assert_eq!(camera.advance(), 0, "the camera was left running");
    h.run_steps(10);
    assert_eq!(camera.opens(), 1);
}

#[test]
fn zones_are_watched_while_their_meters_are_in_view_or_they_drive_something() {
    let _settings = settings_guard();
    let camera = camera("Camera with a zone (ui test)");
    let mut h = show_step(&camera);
    // A zone nothing is mapped to: only its meter could want the camera, and the meter is
    // below the fold with the rest of the card.
    let door = Zone::rect("door", Vec2::new(0.1, 0.1), Vec2::new(0.5, 0.5));
    h.state_mut().editor.project.camera.zones.push(door);
    h.run_steps(10);
    assert!(h.state().vision.is_none());
    assert_eq!(camera.opens(), 0, "an unseen meter turned the camera on");

    // In view, the zone is watched so its meter moves.
    h.get_by_label("Delete zone door").scroll_to_me();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().vision.is_some()
    }));
    assert!(h.query_by_label("Watching").is_some(), "the card's pill");

    // Out of view again, nothing watches and the camera goes off.
    scroll_away(&mut h);
    assert!(h.state().vision.is_none());
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert_eq!(camera.advance(), 0, "the camera was left running");

    // A zone that drives something is the show's business: it is watched wherever the panel
    // is scrolled to, and on every step.
    let key = CamKey::Zone {
        zone: "door".into(),
    };
    let map = &mut h.state_mut().editor.project.camera.map;
    map.learn(key, "/show/blackout", MidiMode::Switch);
    assert!(eventually(|| {
        h.run_steps(1);
        h.state().vision.is_some()
    }));
    step(&mut h, "2 Map");
    h.run_steps(5);
    assert!(h.state().vision.is_some());

    // With the mapping gone only a meter could want it, and Map shows no meters.
    h.state_mut().editor.project.camera.map.mappings.clear();
    h.run_steps(3);
    assert!(h.state().vision.is_none());
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
}

#[test]
fn looking_through_a_camera_that_is_slow_to_open_keeps_the_editor_drawing() {
    let _settings = settings_guard();
    let name = "Slow phone to look through (ui test)";
    let (slow, open, hub) = Slow::hub(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = hub;
    step(&mut h, "1 Setup");
    click(&mut h, "Look through it");
    // The camera is opening, and will be for as long as this test holds it. Every one of
    // these frames is drawn all the same, and says what is going on.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    h.run_steps(5);
    assert!(h.query_by_label("Starting the camera…").is_some());
    assert!(h.query_by_label("starting").is_some(), "the card's pill");
    assert_eq!(h.state().camera.status(), CameraStatus::Starting);
    assert!(h.query_by_label("Camera picture").is_none());

    // It opens: the picture is there without anyone asking again.
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.query_by_label("Camera picture").is_some()
    }));
    assert!(h.query_by_label("Starting the camera…").is_none());
    // The pill is drawn above the picture, so it reads the camera a frame behind it.
    h.run_steps(2);
    assert!(h.query_by_label("on").is_some(), "the card's pill");

    // Closing the preview turns the camera off.
    click(&mut h, "Look through it");
    assert_eq!(h.state().camera.status(), CameraStatus::Off);
    assert_eq!(slow.inner.advance(), 0, "the camera was left running");
}

#[test]
fn a_scan_started_before_its_camera_is_ready_waits_for_it() {
    let _settings = settings_guard();
    let name = "Slow phone to scan with (ui test)";
    let (slow, open, hub) = Slow::hub(FakeCamera::solid(name, 64, 36, [30, 30, 30, 255]));
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().camera = hub;
    h.state_mut()
        .start_scan(Kind::Full, Some("left"), Instant::now())
        .unwrap();
    // The scan is up and waiting; it used to stop on its first frame, the camera not being
    // "available" yet.
    assert!(eventually(|| {
        h.run_steps(1);
        slow.entered() == 1
    }));
    h.run_steps(5);
    assert!(h.query_by_label("Scanning the room").is_some());
    assert!(h
        .query_by_label("Starting the camera. The scan begins as soon as its picture arrives.")
        .is_some());
    assert!(h.state().editor.scan_pattern.is_none());

    // The camera opens and the scan gets going.
    open.send(()).unwrap();
    assert!(eventually(|| {
        h.run_steps(1);
        h.state()
            .scan_session()
            .is_some_and(|s| !s.camera_starting())
    }));
    assert!(h
        .query_by_label("Starting the camera. The scan begins as soon as its picture arrives.")
        .is_none());
    assert!(h.state().scan_session().is_some_and(|s| !s.finished()));
    click(&mut h, "Stop scanning");
    click(&mut h, "Close");
    assert!(h.state().scan_session().is_none());
}
