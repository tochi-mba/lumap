//! The show's camera as the app opens it.

#![allow(clippy::unwrap_used)]

use super::super::camera::fakes::listed;
use super::super::camera::CameraHub;
use super::super::vision::Seen;
use super::super::{Editor, LumapApp};
use lumap_core::camlearn::CamLearn;
use lumap_core::cammap::{CamKey, Gesture};
use lumap_core::geom::Vec2;
use lumap_core::midimap::MidiMode;
use lumap_core::project::{
    demo_project, CameraKind, CameraRole, CameraSlot, Zone, ACTIONCAM_ADDRESS,
};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera};
use lumap_sources::live_input::now_playing::{Direct, FakeMedia, MediaReading};
use lumap_sources::Frame;
use lumap_vision::gestures::GestureReading;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn app() -> LumapApp {
    crate::editor::ui_tests::app(Editor::new(demo_project(), None))
}

fn main_slot(kind: CameraKind) -> CameraSlot {
    CameraSlot {
        id: "main".into(),
        name: "Main camera".into(),
        kind,
        role: CameraRole::Main,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
    }
}

#[test]
fn a_main_action_camera_is_opened_with_the_adapter_it_binds_to() {
    let mut app = app();
    let slot = main_slot(CameraKind::ActionCam {
        address: ACTIONCAM_ADDRESS.into(),
        adapter: Some("192.168.100.30".into()),
        exposure: None,
    });
    let key = slot.kind.stream_key();
    assert_eq!(key, "actioncam://192.168.100.1:8080?bind=192.168.100.30");
    app.editor.edit(move |p| p.camera.views.push(slot));
    // Opened by its stream key, as extra cameras are: not by the bare address, which loses
    // the adapter its stream and keep-alive go out of.
    assert_eq!(app.camera_device().as_deref(), Some(key.as_str()));

    // Held busy by that key, or by its slot, nothing opens it.
    app.set_camera_busy(Some(&key), true);
    assert_eq!(app.camera_device(), None);
    app.set_camera_busy(Some(&key), false);
    app.set_camera_busy(Some("main"), true);
    assert_eq!(app.camera_device(), None);
    app.set_camera_busy(Some("main"), false);
    assert_eq!(app.camera_device().as_deref(), Some(key.as_str()));

    // An adapter given by name is told apart by that name.
    app.editor.edit(|p| {
        p.camera.views[0].kind = CameraKind::ActionCam {
            address: ACTIONCAM_ADDRESS.into(),
            adapter: Some("Wi-Fi 2".into()),
            exposure: None,
        };
    });
    let named = app.editor.project.camera.views[0].kind.stream_key();
    assert_eq!(app.camera_device(), Some(named));
}

#[test]
fn a_main_device_is_still_opened_by_its_name() {
    let mut app = app();
    app.editor.edit(|p| {
        p.camera.views.push(main_slot(CameraKind::Device {
            device: "Test camera".into(),
        }));
    });
    assert_eq!(app.camera_device().as_deref(), Some("Test camera"));
    app.set_camera_busy(Some("Test camera"), true);
    assert_eq!(app.camera_device(), None);
}

const ZONE_CAM: &str = "Zone Cam (live test)";

/// The app with a zone called `door` over the whole picture of a fake camera that sends a
/// picture only when asked; every other pixel of it lights up once the flag is set.
fn watched() -> (LumapApp, Arc<FakeCamera>, Arc<AtomicBool>) {
    let mut app = app();
    app.editor.project.camera.device = ZONE_CAM.into();
    app.editor.project.camera.zones.push(Zone {
        id: "door".into(),
        points: vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        sensitivity: 1.0,
    });
    let somebody = Arc::new(AtomicBool::new(false));
    let there = Arc::clone(&somebody);
    let fake = Arc::new(FakeCamera::stepped(
        vec![CameraInfo::new(ZONE_CAM, ZONE_CAM)],
        Arc::new(move |n| {
            // Every picture differs a little, as a real camera's do.
            let mut f = Frame::solid(64, 36, [20 + (n % 2) as u8, 20, 20, 255]);
            if there.load(Ordering::SeqCst) {
                for px in f.rgba.chunks_exact_mut(4).skip(32).step_by(2) {
                    px[..3].copy_from_slice(&[220, 220, 220]);
                }
            }
            f
        }),
    ));
    app.camera = listed(CameraHub::new(Arc::clone(&fake) as Arc<_>));
    (app, fake, somebody)
}

/// Sends pictures and ticks the app until `done`.
fn run_until(app: &mut LumapApp, fake: &FakeCamera, what: &str, done: impl Fn(&LumapApp) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while !done(app) {
        assert!(Instant::now() < deadline, "{what}");
        fake.advance();
        std::thread::sleep(Duration::from_millis(10));
        app.tick_vision(Instant::now());
    }
}

/// The app has heard of the zone, so the empty room is learned. The camera's first report can
/// come before the zone is asked for: somebody who came in then would be learned as the room.
fn reported(app: &LumapApp) -> bool {
    !app.live.previous.is_empty()
}

/// An automation that puts up a notice when `trigger` comes.
fn automation(id: &str, trigger: RuleTrigger) -> Rule {
    Rule {
        id: id.into(),
        name: id.into(),
        enabled: true,
        trigger,
        conditions: Vec::new(),
        run_during_show: true,
        actions: vec![RuleAction::WallToast {
            text: id.into(),
            duration_ms: 1000,
        }],
        cooldown_seconds: 0.0,
    }
}

#[test]
fn an_automation_on_a_zone_starts_the_camera_and_fires_with_nothing_learned() {
    let (mut app, fake, somebody) = watched();
    let door = RuleTrigger::CameraZone {
        zone: "door".into(),
    };
    app.editor.add_rule(automation("visitor", door));
    app.editor.set_rule_enabled("visitor", false);
    app.tick_vision(Instant::now());
    assert!(app.vision.is_none(), "nothing asks for the camera");

    app.editor.set_rule_enabled("visitor", true);
    run_until(&mut app, &fake, "the camera never reported", reported);
    let fired = |app: &LumapApp| app.editor.rules.engine.last_fired("visitor").is_some();
    assert!(!fired(&app), "nobody is there");
    somebody.store(true, Ordering::SeqCst);
    run_until(&mut app, &fake, "the automation never fired", fired);
}

#[test]
fn one_visit_fires_an_automation_once_and_a_gesture_needs_no_tie() {
    let mut app = app();
    let door = RuleTrigger::CameraZone {
        zone: "door".into(),
    };
    let fist = RuleTrigger::HandGesture {
        gesture: "fist".into(),
    };
    app.editor.add_rule(automation("visitor", door));
    assert!(app.editor.rules_need_zones() && !app.editor.rules_need_hands());
    app.editor.add_rule(automation("stop", fist));
    assert!(app.editor.rules_need_hands());

    // Comes in, wavers, stands still, walks out; then somebody else comes in.
    let mut times = Vec::new();
    let visit = [
        (0.0, false),
        (0.7, false),
        (0.45, false),
        (0.8, false),
        (0.1, true),
        (0.9, true),
        (0.1, false),
        (0.9, false),
    ];
    for (i, (value, stays)) in visit.into_iter().enumerate() {
        app.editor.sources.set_time(1.0 + i as f64);
        app.camera_events(&Seen {
            zones: vec![("door".into(), value)],
            staying: if stays { vec!["door".into()] } else { vec![] },
            gestures: vec![GestureReading {
                gesture: Gesture::Fist,
                value,
            }],
            ..Seen::default()
        });
        let at = app.editor.rules.engine.last_fired("visitor");
        if at.is_some() && times.last() != at.as_ref() {
            times.extend(at);
        }
    }
    assert_eq!(times.len(), 2, "{times:?}");
    assert!(app.editor.rules.engine.last_fired("stop").is_some());
}

#[test]
fn a_live_show_answers_people_and_teaches_nothing() {
    let mut app = app();
    let fist = RuleTrigger::HandGesture {
        gesture: "fist".into(),
    };
    app.editor.add_rule(automation("stop", fist));
    app.editor.cam_learn = Some(CamLearn::new("/cue/go", MidiMode::Button, false));
    let closed = Seen {
        gestures: vec![GestureReading {
            gesture: Gesture::Fist,
            value: 1.0,
        }],
        ..Seen::default()
    };
    app.camera_events(&closed);
    assert!(app.editor.cam_learn.is_some());
    assert!(app.editor.rules.engine.last_fired("stop").is_none());

    app.camera_events(&Seen::default());
    app.editor.show_mode = true;
    app.camera_events(&closed);
    assert!(app.editor.cam_learn.is_none());
    assert!(app.editor.rules.engine.last_fired("stop").is_some());
}

#[test]
fn a_camera_that_stops_lets_go_of_what_it_held() {
    let (mut app, fake, somebody) = watched();
    let key = || CamKey::Zone {
        zone: "door".into(),
    };
    let map = &mut app.editor.project.camera.map;
    map.learn(key(), "/show/blackout", MidiMode::Switch);
    run_until(&mut app, &fake, "the camera never reported", reported);
    let black = |app: &LumapApp| app.editor.project.blackout;
    assert!(!black(&app));
    somebody.store(true, Ordering::SeqCst);
    run_until(&mut app, &fake, "the zone never held the blackout", black);

    // No more pictures. A moment is nothing; after that the blackout ends.
    app.tick_vision(Instant::now());
    assert!(black(&app));
    app.tick_vision(Instant::now() + Duration::from_secs(3));
    assert!(!black(&app), "still held by a camera that stopped");

    // The same when the camera is not watched at all any more.
    let (mut app, fake, somebody) = watched();
    let map = &mut app.editor.project.camera.map;
    map.learn(key(), "/show/blackout", MidiMode::Switch);
    run_until(&mut app, &fake, "the camera never reported", reported);
    somebody.store(true, Ordering::SeqCst);
    run_until(&mut app, &fake, "the zone never held the blackout", black);
    app.stop_watching();
    assert!(!black(&app));
}

#[test]
fn a_sent_show_s_game_sends_nothing_to_another_computer_before_a_yes() {
    let mut app = app();
    let computer = tempfile::tempdir().unwrap();
    app.editor.use_this_computer_in(computer.path());
    let heard = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    heard
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let port = heard.local_addr().unwrap().port();
    let say = || vec![("/lumap/stage/hand".to_string(), vec![0.5_f32, 0.5])];
    app.editor.edit(move |p| {
        p.game.enabled = true;
        p.game.osc_host = "192.0.2.7".into();
        p.game.osc_port = port;
    });
    app.editor.game.pending_game_osc = say();
    app.flush_phone_gamepad_osc();
    assert_eq!(app.editor.game.osc_sent, 0);
    assert!(app.live.game_osc.is_none(), "not even a socket was opened");
    assert_eq!(app.editor.here_questions().addresses.len(), 1);
    assert!(
        app.editor.game.pending_game_osc.is_empty(),
        "what waited is not sent later"
    );

    // To a program on this computer it goes without a question.
    app.editor
        .edit(|p| p.game.osc_host = lumap_core::game::DEFAULT_OSC_HOST.into());
    app.editor.game.pending_game_osc = say();
    app.flush_phone_gamepad_osc();
    assert_eq!(app.editor.game.osc_sent, 1);
    let mut buf = [0u8; 256];
    let n = heard.recv(&mut buf).unwrap();
    assert!(buf[..n].starts_with(b"/lumap/stage/hand"));
}

/// One frame at `at` with the meter of other programs at `peak`: what of the sound went out to
/// the game, by the OSC monitor.
fn heard_sent(
    app: &mut LumapApp,
    meter: &FakeMedia,
    at: Instant,
    peak: f32,
) -> Vec<(String, String)> {
    meter.set(MediaReading {
        peak,
        ..MediaReading::default()
    });
    app.editor.hear_music(at);
    app.editor.game.dev.monitor.clear();
    app.stream_game_vision(&Seen {
        at: Some(at),
        ..Seen::default()
    });
    let lines = app.editor.game.dev.monitor.lines();
    lines
        .filter_map(|l| {
            let what = l.address.strip_prefix("/lumap/stage/audio/")?;
            Some((what.to_string(), l.args.clone()))
        })
        .collect()
}

#[test]
fn a_sent_show_sends_a_game_nothing_of_other_programs_before_a_yes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sent.lumap.toml");
    let game = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    let mut sent = demo_project();
    sent.outside_music = true;
    sent.game.enabled = true;
    sent.game.osc_port = game.local_addr().unwrap().port();
    sent.save(&path).unwrap();
    let cameras = lumap_sources::live_input::camera::backend();
    let computer = Some(dir.path().join("computer"));
    let mut app = crate::editor::ui_tests::app(Editor::open_in(&path, cameras, computer).unwrap());
    let meter = Arc::new(FakeMedia::new(MediaReading::default()));
    app.editor
        .sources
        .listen_outside_with(Box::new(Direct::new(meter.clone())));
    let t0 = Instant::now();
    let at = |k: u32| t0 + Duration::from_millis(50 * u64::from(k));
    for k in 0..5 {
        assert!(heard_sent(&mut app, &meter, at(k), 0.6).is_empty());
    }
    assert_eq!(app.editor.last_outside.level, Some(0.6), "lumap hears it");
    // Nor when a controller asks for it.
    let on = lumap_core::params::ParamPatch {
        address: lumap_core::params::ParamAddress::parse("/music/outside").unwrap(),
        value: lumap_core::params::ParamValue::Bool(true),
    };
    app.editor.handle_control(&on, 0.0);
    for k in 5..10 {
        assert!(heard_sent(&mut app, &meter, at(k), 0.6).is_empty());
    }

    assert!(app.editor.send_heard_music());
    let sent = heard_sent(&mut app, &meter, at(10), 0.6);
    assert!(sent.contains(&("heard".into(), "1.000".into())), "{sent:?}");
    // Taken back, the game is told once that it is silent, and then nothing.
    app.editor.stop_sending_heard_music();
    let zeros = heard_sent(&mut app, &meter, at(11), 0.6);
    assert!(
        zeros.contains(&("energy".into(), "0.000".into())),
        "{zeros:?}"
    );
    assert!(heard_sent(&mut app, &meter, at(12), 0.6).is_empty());
}

#[test]
fn a_game_gets_the_beat_of_another_program_s_music_and_is_told_when_it_stops() {
    let mut app = app();
    let game = std::net::UdpSocket::bind(("127.0.0.1", 0)).unwrap();
    let port = game.local_addr().unwrap().port();
    app.editor.edit(move |p| {
        p.game.enabled = true;
        p.game.osc_port = port;
    });
    assert!(app.editor.send_heard_music());
    let reader = Arc::new(FakeMedia::new(MediaReading::default()));
    app.editor
        .sources
        .listen_outside_with(Box::new(Direct::new(reader.clone())));
    let t0 = Instant::now();
    // 60 frames a second.
    let mut frame = |k: u32, peak: f32| {
        let at = t0 + Duration::from_secs_f64(f64::from(k) / 60.0);
        heard_sent(&mut app, &reader, at, peak)
    };

    // A beat every half second for four seconds, and no song in lumap.
    let (mut beats, mut was) = (Vec::new(), 0.0_f32);
    for k in 0..241 {
        let on_beat = k > 0 && k % 30 == 0;
        for (what, value) in frame(k, if on_beat { 0.8 } else { 0.1 }) {
            match what.as_str() {
                "beat" => {
                    let now: f32 = value.parse().unwrap();
                    if now > was + 0.5 {
                        beats.push(f64::from(k) / 60.0);
                    }
                    was = now;
                }
                "energy" => assert!(value.parse::<f32>().unwrap() > 0.0),
                "heard" => assert_eq!(value, "1.000", "it says the beat is a heard one"),
                _ => {}
            }
        }
    }
    // Perhaps one as the music starts, then each within the two frames between messages.
    beats.retain(|at| *at > 0.25);
    assert!((7..=8).contains(&beats.len()), "{beats:?}");
    for at in &beats {
        let late = at - (at * 2.0).floor() / 2.0;
        assert!(late < 0.05, "{beats:?}");
    }

    // It stops: zeros once, then nothing more.
    let mut stopped = Vec::new();
    for k in 241..260 {
        stopped.extend(frame(k, 0.0));
    }
    let zeros = [
        ("beat", "0.000"),
        ("energy", "0.000"),
        ("bands", "0.000 0.000 0.000"),
        ("heard", "0.000"),
    ];
    assert_eq!(stopped, zeros.map(|(a, b)| (a.to_string(), b.to_string())));

    // And it did go out: the game's own socket has the first of it.
    game.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let mut buf = [0u8; 256];
    let n = game.recv(&mut buf).unwrap();
    assert!(buf[..n].starts_with(b"/lumap/"));
}
