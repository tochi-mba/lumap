//! Whether a camera sees the wall, through the real UI: what its card says, and what a scan
//! asks first. The judging itself is tested in `lumap-vision` and the run in `lumap-session`.

#![allow(clippy::unwrap_used)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use crate::editor::panels::steps::sees::{ANYWAY, NOT_MEANT, SKIP, TITLE};
use crate::editor::panels::Actions;
use crate::editor::scan::{Kind, ScanSession};
use crate::editor::Editor;
use egui_kittest::kittest::Queryable;
use lumap_core::project::{demo_project, LooksAt};
use lumap_sources::live_input::camera::{
    CameraInfo, ControlKind, FakeCamera, FakeControls, FrameFn,
};
use lumap_sources::Frame;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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
    if h.state().editor.project.outputs[0].placement.is_none() {
        h.state_mut().editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
            monitor: "DISPLAY1".into(),
            x: 0,
            y: 0,
        });
    }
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

/// Blackout while the camera is checked ends the check, and the scan that waited for it with it:
/// nothing is left to start when the Blackout is lifted.
#[test]
fn blackout_during_the_check_drops_the_scan_that_waited_for_it() {
    let _settings = settings_guard();
    let mut h = with_camera("Camera checked into the dark (ui test)");
    scan(&mut h);
    assert!(h.state().live.sight.waits(), "the scan waits for the check");
    h.state_mut().editor.project.blackout = true;
    h.run_steps(1);
    let app = h.state();
    assert!(!app.live.sight.waits(), "dropped, not kept");
    assert!(app.scan_session().is_none() && app.editor.scan_pattern.is_none());
    let why = app.panels.error.clone().unwrap_or_default();
    assert!(why.contains("blacked out"), "{why}");
    h.state_mut().panels.error = None;
    h.state_mut().editor.project.blackout = false;
    h.run_steps(30);
    let app = h.state();
    assert!(!app.live.sight.waits() && app.scan_session().is_none());
    assert!(app.editor.scan_pattern.is_none());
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

/// What is on the wall, for a camera to see.
type Wall = Arc<Mutex<Option<Arc<Frame>>>>;

/// The editor with one camera called `name` that can be set. It sees what is on the wall, right
/// at an exposure of 1/64 s and four times too bright by itself.
fn that_can_be_set(name: &str) -> (Harness<'static, LumapApp>, Arc<FakeControls>, Wall) {
    let (controls, wall) = (Arc::new(FakeControls::webcam()), Wall::default());
    let (set, up) = (Arc::clone(&controls), Arc::clone(&wall));
    let frames: FrameFn = Arc::new(move |_| {
        let exposure = set.real(ControlKind::Exposure).unwrap();
        let time = if exposure.auto { -4 } else { exposure.value };
        let light = 2f64.powi(time + 6);
        let wall = up.lock().unwrap().clone();
        Frame::from_fn(384, 216, |x, y| {
            let lit = (32..352).contains(&x) && (18..198).contains(&y);
            let v = wall.as_ref().filter(|_| lit).map_or(0, |f| {
                let (px, py) = ((x - 32) * f.width / 320, (y - 18) * f.height / 180);
                f.rgba[((py * f.width + px) * 4) as usize]
            });
            let v = ((20.0 + f64::from(v) * 0.8) * light).min(255.0) as u8;
            [v, v, v, 255]
        })
    });
    let camera = FakeCamera::new(vec![CameraInfo::new(name, name)], 20, frames)
        .with_controls(Arc::clone(&controls));
    let mut h = harness(Editor::new(demo_project(), None));
    let app = h.state_mut();
    app.editor.project.outputs[0].placement = Some(lumap_core::project::Placement {
        monitor: "DISPLAY1".into(),
        x: 0,
        y: 0,
    });
    app.camera = listed(CameraHub::new(Arc::new(camera) as Arc<_>));
    app.editor.project.camera.device = name.into();
    app.settings.prove_camera = false;
    (h, controls, wall)
}

/// Runs lumap in real time, its wall seen by the camera, until `done`. A scan's camera warms up
/// for two and a half seconds first.
fn run_until(
    h: &mut Harness<'static, LumapApp>,
    wall: &Wall,
    done: impl Fn(&Harness<'static, LumapApp>) -> bool,
) {
    let asked = Instant::now();
    while !done(h) {
        assert!(asked.elapsed() < Duration::from_secs(90), "it never came");
        let shown = h.state().editor.scan_pattern.as_ref();
        *wall.lock().unwrap() = shown.map(|(_, frame)| Arc::clone(frame));
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
}

#[test]
fn a_scan_sets_the_camera_unless_the_person_says_no() {
    let _settings = settings_guard();
    for yes in [true, false] {
        let name = format!("Camera to set or not: {yes} (ui test)");
        let (mut h, controls, wall) = that_can_be_set(&name);
        assert!(h.state().own_camera_settings().is_some(), "on at first");
        if !yes {
            h.state_mut().panels.settings_open = true;
            h.run_steps(3);
            click(&mut h, crate::editor::panels::settings::SET_CAMERA);
            assert!(!h.state().settings.set_camera_for_scan);
            h.state_mut().panels.settings_open = false;
        }
        scan(&mut h);
        // The scan's own first photo is of white, once the camera is set or left alone.
        run_until(&mut h, &wall, |h| {
            let setting = h
                .state()
                .scan_session()
                .and_then(ScanSession::camera_setting);
            let shown = h.state().editor.scan_pattern.as_ref();
            let white = shown.is_some_and(|(_, f)| f.rgba.iter().all(|v| *v == 255));
            setting.is_none() && white
        });
        let held = |kind| !controls.real(kind).unwrap().auto;
        assert_eq!(!controls.sets().is_empty(), yes);
        assert_eq!(held(ControlKind::Exposure), yes);
    }
}

#[test]
fn the_switch_that_sets_the_camera_says_how_long_that_takes() {
    use crate::editor::panels::settings::SET_CAMERA;
    let _settings = settings_guard();
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().panels.settings_open = true;
    settle(&mut h);
    let time = "takes up to about a minute with each projector";
    // The window scrolls and lays itself out again, as in `click`.
    h.get_by_label(SET_CAMERA).scroll_to_me();
    h.run_steps(20);
    h.get_by_label(SET_CAMERA).scroll_to_me();
    h.run_steps(6);
    assert_eq!(h.query_all_by_label_contains(time).count(), 0);
    h.get_by_label(SET_CAMERA).hover();
    // Half a second of a still pointer brings a tooltip up; a step is a quarter of one.
    h.run_steps(6);
    assert!(
        h.query_all_by_label_contains(time).count() >= 1,
        "the setting does not say: {time}"
    );
}

#[test]
fn a_scan_started_in_the_app_sets_the_camera_and_closing_lumap_hands_it_back() {
    let _settings = settings_guard();
    let (mut h, controls, wall) = that_can_be_set("Camera set by the app (ui test)");
    scan(&mut h);
    let held = |kind| !controls.real(kind).unwrap().auto;
    run_until(&mut h, &wall, |_| {
        held(ControlKind::Exposure) && held(ControlKind::Focus)
    });
    let kept = lumap_session::camera::keep::path().unwrap();
    assert!(kept.is_file(), "its own settings are on the disk");

    // The window's own close button, with nothing to save: lumap goes without a question.
    assert!(!h.state().editor.dirty);
    h.input_mut()
        .viewports
        .entry(egui::ViewportId::ROOT)
        .or_default()
        .events
        .push(egui::ViewportEvent::Close);
    h.step();
    assert!(h.state().closing.get());
    assert!(!h.state().close_confirmed && h.state().editor.pending.is_none());
    drop(h);
    crate::editor::event_loop::finish_after_the_app();
    let is = |kind| {
        let c = controls.real(kind).unwrap();
        (c.value, c.auto)
    };
    assert_eq!(is(ControlKind::Exposure), (-4, true));
    assert_eq!(is(ControlKind::Gain), (64, false));
    assert_eq!(is(ControlKind::WhiteBalance), (4600, true));
    assert!(is(ControlKind::Focus).1);
    assert!(!kept.exists(), "nothing is left to put back");
}

#[test]
fn a_camera_lent_when_lumap_starts_has_its_settings_back_once_it_is_free() {
    let _settings = settings_guard();
    let name = "Lent at the start (ui test)";
    let (mut h, controls, _wall) = that_can_be_set(name);
    // What a lumap that crashed while it held the exposure left.
    let kept = lumap_session::camera::keep::path().unwrap();
    let text = format!(
        "[[cameras]]\ndevice = \"{name}\"\n\n[[cameras.controls]]\nwhat = \"exposure\"\n\
         value = -4\nauto = true\nstep = 1\ntried = [-6]\n"
    );
    std::fs::write(&kept, text).unwrap();
    controls.set_elsewhere(ControlKind::Exposure, -6, false);
    h.state_mut().set_camera_busy(Some(name), true);
    h.run_steps(2);
    lumap_session::camera::keep::finish(Duration::from_secs(10));
    assert!(controls.sets().is_empty(), "another app has it");
    assert!(kept.is_file());

    h.state_mut().set_camera_busy(Some(name), false);
    h.run_steps(2);
    assert!(eventually(|| !kept.exists()));
    let exposure = controls.real(ControlKind::Exposure).unwrap();
    assert_eq!((exposure.value, exposure.auto), (-4, true));
}
