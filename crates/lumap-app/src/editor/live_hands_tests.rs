#![allow(clippy::unwrap_used, clippy::float_cmp, clippy::panic)]

use super::*;
use crate::editor::camera::fakes::{eventually, listed};
use crate::editor::camera::CameraHub;
use lumap_core::project::demo_project;
use lumap_session::hand_look::{HandLook, Look};
use lumap_session::vision::Seen;
use lumap_sources::live_input::camera::{CameraInfo, ControlKind, FakeCamera, FakeControls};
use lumap_vision::fake_hand::{hand, Held as Shape};
use lumap_vision::gestures::GestureReading;
use std::sync::Arc;

/// What the hand in one picture is doing: how it is held, where it is and what it reads.
type Doing = (Option<Shape>, Vec2, f64);

fn report(camera: &str, picture: f64, (held, at, value): Doing, gesture: Gesture) -> Seen {
    Seen {
        camera: camera.into(),
        hands: held.map(|h| hand(h, at, 10.0, 1)).into_iter().collect(),
        gestures: vec![GestureReading { gesture, value }],
        size: (160, 90),
        taken_secs: Some(picture),
        ..Seen::default()
    }
}

/// An editor whose left projector is scanned by `camera`, with Hands on, and a corner of a
/// surface near where a hand at (80, 45) in the picture points. Gives the surface too.
fn by_a_corner(camera: &str) -> (LumapApp, String) {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let mut scan = crate::editor::wall::tests::leaning_scan("left");
    scan.stats.camera = camera.into();
    app.editor.scans.put(scan);
    app.editor.edit_on_wall = true;
    app.canvas.hands_map = true;
    pinch(&mut app, camera, 0.0, (Some(Shape::Open), START, 0.0));
    let at = app.editor.hand_cursor["left"].0;
    let id = app.editor.project.surfaces_for_output("left")[0].id.clone();
    let Some(WarpKind::Quad(mut quad)) = app.editor.project.surface(&id).map(|s| s.warp.clone())
    else {
        panic!("the demo's left wall has four corners");
    };
    quad.set_corner(0, at + Vec2::new(0.02, -0.01));
    app.editor.set_warp(&id, WarpKind::Quad(quad));
    app.editor.commit();
    (app, id)
}

const START: Vec2 = Vec2::new(80.0, 45.0);

fn pinch(app: &mut LumapApp, camera: &str, picture: f64, doing: Doing) {
    app.hand_cursor(&report(camera, picture, doing, Gesture::Pinch));
}

fn corner(app: &LumapApp, id: &str) -> Vec2 {
    match &app.editor.project.surface(id).unwrap().warp {
        WarpKind::Quad(quad) => quad.corners[0],
        WarpKind::Bezier(_) => panic!("it became a curve"),
    }
}

#[test]
fn a_grabbed_corner_keeps_its_distance_and_one_drag_is_one_undo() {
    let camera = "Wall camera (grab test)";
    let (mut app, id) = by_a_corner(camera);
    let (before, steps) = (corner(&app, &id), app.editor.history.undo_len());
    let there = |at| (Some(Shape::Pinch), at, 1.0);
    // Held for a third of a second: it is taken hold of, and does not jump to the hand.
    for i in 1..=10 {
        pinch(&mut app, camera, 1.0 + f64::from(i) / 30.0, there(START));
    }
    let from = app.editor.hand_cursor["left"].0;
    assert_eq!(corner(&app, &id), before);
    assert_eq!(app.editor.history.undo_len(), steps);
    // Twenty pixels to the right in a second, and one picture on the way misses the hand.
    for i in 1..=30 {
        let at = START + Vec2::new(f64::from(i) * 20.0 / 30.0, 0.0);
        let picture = 1.4 + f64::from(i) / 30.0;
        if i == 15 {
            let held = corner(&app, &id);
            pinch(&mut app, camera, picture, (None, at, 1.0));
            assert_eq!(corner(&app, &id), held, "nothing moves unseen");
        } else {
            pinch(&mut app, camera, picture, there(at));
        }
    }
    let gone = app.editor.hand_cursor["left"].0 - from;
    assert!(gone.length() > 0.08, "{gone:?}");
    let moved = corner(&app, &id) - before;
    assert!(moved.distance(gone) < 1e-9, "{moved:?} for {gone:?}");
    // Let go, and moved away: the corner stays.
    let end = corner(&app, &id);
    for i in 1..=10 {
        let away = START + Vec2::new(-20.0, 10.0);
        let open = (Some(Shape::Open), away, 0.0);
        pinch(&mut app, camera, 2.5 + f64::from(i) / 30.0, open);
    }
    assert_eq!(corner(&app, &id), end);
    assert_eq!(app.editor.history.undo_len(), steps + 1);
    assert!(app.editor.undo());
    assert_eq!(corner(&app, &id), before);
}

#[test]
fn a_pinch_that_does_not_last_moves_no_corner() {
    let camera = "Wall camera (short pinch test)";
    let (mut app, id) = by_a_corner(camera);
    let before = corner(&app, &id);
    for i in 0..5 {
        let at = START + Vec2::new(f64::from(i) * 4.0, 0.0);
        let doing = (Some(Shape::Pinch), at, 1.0);
        pinch(&mut app, camera, 1.0 + f64::from(i) / 30.0, doing);
    }
    let open = (Some(Shape::Open), START, 0.0);
    pinch(&mut app, camera, 1.2, open);
    assert_eq!(corner(&app, &id), before);
}

#[test]
fn a_show_that_starts_lets_go_of_the_corner() {
    let camera = "Wall camera (grab in a show test)";
    let (mut app, _) = by_a_corner(camera);
    let there = (Some(Shape::Pinch), START, 1.0);
    pinch(&mut app, camera, 1.0, there);
    assert!(app.live.hands.grab.is_some());
    app.editor.show_mode = true;
    pinch(&mut app, camera, 1.03, there);
    assert!(app.live.hands.grab.is_none());
}

/// An app whose show has paint `id` drawn by hand, with something on it.
fn painted(id: &str) -> LumapApp {
    let mut project = demo_project();
    project.sources.push(lumap_core::project::Source {
        id: id.into(),
        kind: SourceKind::Paint {
            projector: "left".into(),
            input: PaintInput::Hand,
            brush: lumap_core::project::Brush::default(),
            color: [1.0; 4],
            size: 8.0,
            fade_seconds: 0.0,
        },
    });
    crate::editor::room::bring_paint_back(id);
    crate::editor::room::note_strokes(id, 2);
    crate::editor::ui_tests::app(Editor::new(project, None))
}

fn fist(app: &mut LumapApp, picture: f64, closed: bool) {
    let doing = if closed {
        (Some(Shape::Fist), START, 1.0)
    } else {
        (Some(Shape::Open), START, 0.0)
    };
    app.hold_fist(&report("", picture, doing, Gesture::Fist), Instant::now());
}

#[test]
fn a_fist_held_for_a_second_wipes_once_and_undo_brings_it_back() {
    let mut app = painted("paint-held-fist");
    // The sign counts from 0.25 s on, so 0.75 s more make the second.
    for i in 0..=7 {
        fist(&mut app, f64::from(i) * 0.1, true);
        let wiping = app.editor.hands.wiping.unwrap();
        assert!((wiping - (0.25 + f64::from(i) * 0.1)).abs() < 1e-9);
        assert!(!app.editor.can_bring_paint_back(), "picture {i}");
    }
    fist(&mut app, 0.8, true);
    assert!(app.editor.can_bring_paint_back());
    assert_eq!(app.editor.hands.wiping, None);
    assert!(app.editor.undo());
    // It stays closed: that is the same fist.
    for i in 9..30 {
        fist(&mut app, f64::from(i) * 0.1, true);
    }
    assert!(!app.editor.can_bring_paint_back());
}

#[test]
fn a_false_fist_and_half_a_second_of_one_wipe_nothing() {
    let mut app = painted("paint-false-fist");
    fist(&mut app, 0.0, true);
    fist(&mut app, 0.1, false);
    assert_eq!(app.editor.hands.wiping, None);
    for i in 2..=7 {
        fist(&mut app, f64::from(i) * 0.1, true);
    }
    fist(&mut app, 0.8, false);
    assert_eq!(app.editor.hands.wiping, None);
    assert!(!app.editor.can_bring_paint_back());
    // Two pictures five seconds apart are not a fist held for five seconds.
    fist(&mut app, 1.0, true);
    fist(&mut app, 6.0, true);
    assert!(!app.editor.can_bring_paint_back());
}

fn told(signs: &[CamEvent], gesture: Gesture) -> f64 {
    let key = CamKey::Gesture { gesture };
    signs.iter().find(|s| s.key == key).unwrap().value
}

#[test]
fn a_mapped_pinch_waits_and_swipes_are_the_person_s() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let now = Instant::now();
    let there = (Some(Shape::Pinch), START, 1.0);
    let at = |picture| report("", picture, there, Gesture::Pinch);
    // Nothing at all until then: a fader that is tied to it does not move.
    for picture in [1.0, 1.1, 1.2] {
        assert_eq!(told(&app.signs(&at(picture), now), Gesture::Pinch), 0.0);
    }
    assert!(told(&app.signs(&at(1.3), now), Gesture::Pinch) >= 0.5);
    // One that only draws is no sign, however long it lasts.
    let mut pen = at(1.4);
    pen.only_draws = true;
    assert_eq!(told(&app.signs(&pen, now), Gesture::Pinch), 0.0);
    let half = report("", 1.5, (Some(Shape::Fist), START, 0.4), Gesture::Fist);
    assert_eq!(told(&app.signs(&half, now), Gesture::Fist), 0.0);

    let swipe = report("", 2.0, there, Gesture::SwipeLeft);
    assert_eq!(told(&app.signs(&swipe, now), Gesture::SwipeLeft), 1.0);
    app.editor.project.camera.looks_at = Some(LooksAt::People);
    assert_eq!(told(&app.signs(&swipe, now), Gesture::SwipeRight), 1.0);
}

#[test]
fn a_sign_held_when_hands_are_switched_off_is_let_go() {
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.camera_events(&report(
        "",
        1.0,
        (Some(Shape::Fist), START, 1.0),
        Gesture::Fist,
    ));
    let signs = app.signs(&Seen::default(), Instant::now());
    assert_eq!(told(&signs, Gesture::Fist), 0.0);
    app.camera_events(&Seen::default());
    assert!(app.live.previous.iter().all(|e| e.value == 0.0));
}

/// An app that can follow hands, with "Try your hands" open and what that makes of the frame.
fn trying(mut app: LumapApp) -> LumapApp {
    app.panels.try_hand.pretend_models();
    app.panels.try_hand.open = true;
    app.live.hands.wall_matters = true;
    app.editor.hands.trying = app.only_trying();
    assert!(app.editor.hands.trying);
    app
}

/// The hand in the picture `i` of thirty a second, and what is told of it.
fn look(app: &mut LumapApp, camera: &str, i: u32, at: Vec2) -> HandSight {
    let now = Instant::now();
    let doing = (Some(Shape::Fist), at, if i < 6 { 0.49 } else { 1.0 });
    let seen = Seen {
        at: Some(now),
        changed: Some(now),
        ..report(camera, 10.0 + f64::from(i) / 30.0, doing, Gesture::Fist)
    };
    app.hand_cursor(&seen);
    app.panels.seen = Some(seen);
    app.tell_of_the_hand(now);
    app.panels.try_hand.news.as_ref().unwrap().sight.clone()
}

/// What the worker of a camera set by `controls` says of a hand held still in front of it. The
/// brightness follows the exposure and the gain, from 120 at 1/16 s.
fn seen_through(controls: &FakeControls, camera: &str) -> Seen {
    let value = |kind| controls.real(kind).unwrap();
    let exposure = value(ControlKind::Exposure);
    let time = if exposure.auto { -4 } else { exposure.value };
    let gain = f64::midpoint(1.0, f64::from(value(ControlKind::Gain).value) / 64.0);
    let light = (120.0f64 / 255.0).powf(2.2) * 2f64.powi(time + 4) * gain;
    let bright = 255.0 * light.min(1.0).powf(1.0 / 2.2);
    let now = Instant::now();
    Seen {
        at: Some(now),
        changed: Some(now),
        look: Look {
            hand: Some(HandLook {
                bright,
                grain: 2.0,
                sharp: 0.5,
                sure: 0.9,
                speed: 0.0,
            }),
            level: bright * 0.6,
            bands: 0.0,
        },
        ..report(camera, 1.0, (Some(Shape::Open), START, 0.0), Gesture::Fist)
    }
}

/// Runs the app's own look through its cameras until `done`, its worker finding a hand.
fn watched_until(app: &mut LumapApp, controls: &FakeControls, done: impl Fn(&LumapApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(app) {
        assert!(Instant::now() < deadline, "it never came");
        if let Some(worker) = &app.vision {
            let seen = seen_through(controls, worker.camera());
            *worker.shared().seen.lock().unwrap() = seen;
        }
        app.tick_vision(Instant::now());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_app_sets_the_camera_for_a_hand_and_a_scan_takes_it_over() {
    let _settings = crate::editor::ui_tests::settings_guard();
    let camera = "Webcam (set for hands test)";
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let controls = Arc::new(FakeControls::webcam());
    // It sends no picture of its own, so the worker says only what the test has it say.
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new(camera, camera)],
        Arc::new(|_| lumap_sources::Frame::solid(64, 36, [90, 90, 90, 255])),
    );
    let fake = fake.with_controls(Arc::clone(&controls));
    app.camera = listed(CameraHub::new(Arc::new(fake)));
    app.editor.project.camera.device = camera.into();
    app.panels.try_hand.open = true;
    let exposure = || {
        let c = controls.real(ControlKind::Exposure).unwrap();
        (c.value, c.auto)
    };
    let held = |app: &LumapApp| app.panels.try_hand.camera.held.is_some();
    watched_until(&mut app, &controls, held);
    assert_eq!(exposure(), (-7, false));
    let view = app.panels.try_hand.camera.clone();
    assert_eq!(view.held.as_deref(), Some(camera));
    assert!(view.told.unwrap().contains("1/128"));

    // The live show follows hands with it too.
    app.panels.try_hand.open = false;
    app.canvas.hands_map = true;
    app.editor.show_mode = true;
    app.tick_vision(Instant::now());
    assert_eq!(exposure(), (-7, false));

    // Whatever measures the wall comes first.
    let pattern = Arc::new(lumap_sources::Frame::solid(8, 8, [0, 0, 0, 255]));
    app.editor.scan_pattern = Some(("left".into(), pattern));
    app.tick_vision(Instant::now());
    assert!(eventually(|| exposure() == (-4, true)));
    app.editor.scan_pattern = None;
    watched_until(&mut app, &controls, held);

    // So does the person.
    app.panels.try_hand.camera.set = Some(false);
    app.tick_vision(Instant::now());
    assert!(!app.settings.set_camera_for_hands);
    assert!(eventually(|| exposure() == (-4, true)));
    app.panels.try_hand.camera.set = Some(true);
    app.tick_vision(Instant::now());
    assert!(app.settings.set_camera_for_hands);
}

#[test]
fn a_hand_is_told_of_by_where_the_scan_can_place_it() {
    let camera = "Wall camera (where is it test)";
    // Each starts anew: a line stands for a second.
    let fresh = |scan_by: Option<&str>| match scan_by {
        Some(by) => trying(by_a_corner(by).0),
        None => trying(crate::editor::ui_tests::app(Editor::new(
            demo_project(),
            None,
        ))),
    };
    assert_eq!(look(&mut fresh(None), camera, 0, START), HandSight::NoMap);
    let other = Some("Another camera (where is it test)");
    assert_eq!(look(&mut fresh(other), camera, 0, START), HandSight::NoMap);
    let mut here = fresh(Some(camera));
    assert_eq!(look(&mut here, camera, 0, START), HandSight::Seen);
    let corner = Vec2::new(4.0, 4.0);
    let off = look(&mut fresh(Some(camera)), camera, 0, corner);
    assert_eq!(off, HandSight::OffTheWall);
    // Signs need no place on the wall.
    let mut signs = fresh(None);
    signs.live.hands.wall_matters = false;
    assert_eq!(look(&mut signs, camera, 0, START), HandSight::Seen);
}

#[test]
fn a_sign_fills_up_and_is_ticked_while_the_window_is_open() {
    let camera = "Wall camera (tick test)";
    let mut app = trying(by_a_corner(camera).0);
    look(&mut app, camera, 0, START);
    look(&mut app, camera, 3, START);
    let sign = |app: &LumapApp| app.panels.try_hand.news.as_ref().unwrap().sign.unwrap();
    assert!(sign(&app).hold > 0.4 && !sign(&app).counts());
    assert!(!app.panels.try_hand.signs.was_read(Gesture::Fist));
    look(&mut app, camera, 6, START);
    assert!(sign(&app).counts());
    assert!(app.panels.try_hand.signs.was_read(Gesture::Fist));
    app.panels.try_hand.open = false;
    look(&mut app, camera, 7, START);
    assert!(!app.panels.try_hand.signs.was_read(Gesture::Fist));
}

#[test]
fn hands_that_are_only_tried_change_nothing_in_the_show() {
    let camera = "Wall camera (nothing changes test)";
    let (app, id) = by_a_corner(camera);
    let mut app = trying(app);
    let (before, steps) = (corner(&app, &id), app.editor.history.undo_len());
    for i in 0..20 {
        let at = START + Vec2::new(f64::from(i), 0.0);
        let doing = (Some(Shape::Pinch), at, 1.0);
        pinch(&mut app, camera, 1.0 + f64::from(i) / 30.0, doing);
    }
    assert_eq!(corner(&app, &id), before);
    assert_eq!(app.editor.history.undo_len(), steps);
    // The room, the menus and the games hear of no hand; the ring still shows it to whoever
    // tries.
    assert!(app.editor.hand_cursor.is_empty());
    assert_eq!(
        app.editor.hand_ring("left").map(|(_, down)| down),
        Some(true)
    );

    // A blackout tied to a fist stays off.
    app.editor.project.camera.hand_signs_may_blackout = true;
    app.editor.project.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Fist,
        },
        "/show/blackout",
        lumap_core::midimap::MidiMode::Switch,
    );
    let closed = report(camera, 3.0, (Some(Shape::Fist), START, 1.0), Gesture::Fist);
    app.camera_events(&closed);
    assert!(!app.editor.project.blackout);
    assert!(app.for_the_show(&closed).hands.is_empty());

    // Nor does it come on as the window closes with the fist still held: only the next one is
    // meant.
    app.panels.seen = Some(closed.clone());
    app.panels.try_hand.open = false;
    app.editor.hands.trying = app.only_trying();
    app.camera_events(&closed);
    assert!(!app.editor.project.blackout);
    app.panels.seen = Some(report(
        camera,
        4.0,
        (Some(Shape::Open), START, 0.0),
        Gesture::Fist,
    ));
    app.editor.hands.trying = app.only_trying();
    assert!(!app.editor.hands.trying);
    app.camera_events(&closed);
    assert!(app.editor.project.blackout);
}

#[test]
fn a_fist_wipes_nothing_while_hands_are_only_tried() {
    let mut app = trying(painted("paint-tried-fist"));
    for i in 0..30 {
        fist(&mut app, f64::from(i) * 0.1, true);
    }
    assert!(!app.editor.can_bring_paint_back());
}

#[test]
fn game_mode_alone_evaluates_auto_hands_and_streams_hand_osc() {
    use lumap_core::game_auto_hands::{
        CAMERA_OFF_MSG, CAMERA_UNSUPPORTED_MSG, FIX_TURN_CAMERA_ON_LABEL, FOLLOWING_HANDS_MSG,
        HANDS_OFF_MSG, NO_CAMERA_MSG,
    };
    use lumap_sources::live_input::camera::FakeRig;
    use std::net::UdpSocket;

    let sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    sock.set_read_timeout(Some(Duration::from_millis(250)))
        .unwrap();
    let port = sock.local_addr().unwrap().port();

    let cam_name = "Game Auto Cam";
    let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    app.camera = listed(CameraHub::new(Arc::new(FakeRig::new(Vec::new()))));
    app.editor.project.camera.device.clear();
    app.editor.project.game.enabled = true;
    app.editor.project.game.stream_vision = true;
    app.editor.project.game.osc_host = "127.0.0.1".into();
    app.editor.project.game.osc_port = port;
    if let Some(asked) = app.editor.asked_game() {
        app.editor.allow_address(&asked);
    }

    // Missing camera reports "No camera" and never triggers blackout or recording.
    app.watch_vision(Instant::now(), false);
    let d_missing = app.live.hands.auto_decision.unwrap();
    assert_eq!(d_missing.status_line, NO_CAMERA_MSG);
    assert!(!d_missing.follow_hands);
    assert!(!d_missing.may_trigger_blackout);
    assert!(!d_missing.may_trigger_recording);

    // Camera off reports "The camera is off" with "Turn the camera on again".
    let rig = FakeRig::new(vec![FakeCamera::solid(cam_name, 64, 36, [40, 40, 40, 255])]);
    app.camera = listed(CameraHub::new(Arc::new(rig)));
    app.editor.project.camera.device = cam_name.into();
    app.live.camera_busy = true;
    app.watch_vision(Instant::now(), false);
    let d_off = app.live.hands.auto_decision.unwrap();
    assert_eq!(d_off.status_line, CAMERA_OFF_MSG);
    assert_eq!(d_off.fix_action, Some(FIX_TURN_CAMERA_ON_LABEL));
    assert!(!app.live.hands.wanted);

    // Camera back on with nothing else wanting hands (no Try your hands, no rule, no built-in game).
    app.live.camera_busy = false;
    app.watch_vision(Instant::now(), false);
    let d_on = app.live.hands.auto_decision.unwrap();
    assert!(!d_on.may_trigger_blackout);
    assert!(!d_on.may_trigger_recording);
    if crate::editor::panels::steps::room::hands_missing().is_none() {
        assert_eq!(d_on.status_line, FOLLOWING_HANDS_MSG);
        assert!(d_on.follow_hands);
        assert!(d_on.send_to_game_osc);
        assert!(app.live.hands.wanted);
    } else {
        assert_eq!(d_on.status_line, CAMERA_UNSUPPORTED_MSG);
    }

    // With stream_vision ticked, a hand in the picture reaches the OSC listener on the port.
    let seen = report(
        cam_name,
        1.0,
        (Some(Shape::Open), START, 0.0),
        Gesture::Pinch,
    );
    app.stream_game_vision(&seen);
    let mut saw_hand_osc = false;
    let mut buf = [0u8; 1024];
    for _ in 0..16 {
        let Ok((n, _)) = sock.recv_from(&mut buf) else {
            break;
        };
        if buf[..n].starts_with(b"/lumap/hand/0\0") {
            saw_hand_osc = true;
            break;
        }
    }
    assert!(saw_hand_osc, "OSC listener must receive /lumap/hand/0");

    // Drain any extra stage packets from the first call before verifying silence after unticking.
    sock.set_nonblocking(true).unwrap();
    while sock.recv_from(&mut buf).is_ok() {}
    sock.set_nonblocking(false).unwrap();
    sock.set_read_timeout(Some(Duration::from_millis(250)))
        .unwrap();

    // Unticking the box stops following hands and sends nothing over OSC.
    app.editor.project.game.stream_vision = false;
    app.watch_vision(Instant::now(), false);
    let d_unticked = app.live.hands.auto_decision.unwrap();
    assert_eq!(d_unticked.status_line, HANDS_OFF_MSG);
    assert!(!d_unticked.follow_hands);
    assert!(!app.live.hands.wanted);
    assert!(app.live.hands.pointers.is_empty());

    app.stream_game_vision(&seen);
    assert!(sock.recv_from(&mut buf).is_err());
}
