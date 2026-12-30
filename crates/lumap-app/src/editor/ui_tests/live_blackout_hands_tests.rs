//! Tests for Track C live-show safety (C1-C6):
//! - C1: Blackout and GO work over open dialogs, held keys do not repeat, `go_guard` defaults to
//!   0.3 s for new shows while old TOML keeps 0.0, BLACKOUT pill + plain text shown in show mode,
//!   and OSC / remote blackout work with a modal open.
//! - C2: Blackout held by a camera sign/zone releases when let go even while teaching.
//! - C3: A Blackout a person pressed is never ended by a sign, zone, 0.45 dip, or camera stop.
//! - C4: Blackout cannot be taught as a fader; saved fader ties coerce to switch (camera & MIDI).
//! - C5: `H` toggles hands in show mode (not in text boxes), B works with hands off.
//! - C6: Hand signs never start a recording (one-time status message), never black out unless
//!   ticked, old shows auto-tick `hand_signs_may_blackout`, and zones keep working.

use super::super::vision::Seen;
use super::{app, harness, settle};
use crate::editor::Editor;
use eframe::egui::{self, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use lumap_core::cammap::{CamKey, Gesture};
use lumap_core::midimap::{MidiEvent, MidiKey, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::{demo_project, Project, DEFAULT_GO_GUARD};
use lumap_core::rules::{Rule, RuleAction, RuleTrigger};
use lumap_vision::gestures::GestureReading;

fn press_key(
    h: &mut egui_kittest::Harness<'static, crate::editor::LumapApp>,
    key: Key,
    repeat: bool,
) {
    let ev = egui::Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat,
        modifiers: Modifiers::NONE,
    };
    h.input_mut().events.push(ev);
}

fn seen_gesture(gesture: Gesture, value: f64) -> Seen {
    Seen {
        gestures: vec![GestureReading { gesture, value }],
        ..Seen::default()
    }
}

fn seen_zone(zone: &str, value: f64) -> Seen {
    Seen {
        zones: vec![(zone.into(), value)],
        ..Seen::default()
    }
}

#[test]
fn blackout_works_over_help_and_confirm_and_shows_words_in_show_mode() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    h.state_mut().panels.help = true;
    settle(&mut h);

    // B over Help sheet blacks the wall out and leaves Help open.
    press_key(&mut h, Key::B, false);
    h.run_steps(2);
    assert!(h.state().editor.project.blackout);
    assert!(h.state().panels.help, "Help stays open under blackout");
    assert!(h.query_by_label("BLACKOUT").is_some());
    assert!(h
        .query_by_label("Press B to bring the light back")
        .is_some());
    h.input_mut().events.push(egui::Event::Key {
        key: Key::B,
        physical_key: None,
        pressed: false,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(1);

    // B again over a confirm modal lifts blackout and keeps the modal open.
    h.state_mut().panels.help = false;
    h.state_mut().panels.golive = true;
    settle(&mut h);
    let wants_kb = h.ctx.egui_wants_keyboard_input();
    let focused = h.ctx.memory(egui::Memory::focused);
    press_key(&mut h, Key::B, false);
    h.run_steps(2);
    assert!(
        !h.state().editor.project.blackout,
        "B over golive modal failed: wants_kb={wants_kb} focused={focused:?} active_modal={:?} live={} last_patch={:?}",
        h.state().active_modal(),
        h.state().editor.show_mode,
        h.state().editor.last_patch,
    );
    assert!(h.state().panels.golive);

    // OSC /show/blackout 1 and remote blackout still work with a modal open.
    let patch = ParamPatch {
        address: ParamAddress::parse("/show/blackout").unwrap(),
        value: ParamValue::Bool(true),
    };
    assert!(h.state_mut().editor.handle_control(&patch, 1.0));
    assert!(h.state().editor.project.blackout);
    assert!(h.state().panels.golive);
}

#[test]
fn held_b_space_and_escape_fire_once_without_strobing_or_exiting() {
    let mut p = demo_project();
    p.go_guard = 0.0;
    let mut ed = Editor::new(p, None);
    ed.store_cue("One", 0.0);
    ed.store_cue("Two", 0.0);
    ed.store_cue("Three", 0.0);
    let mut h = harness(ed);
    h.state_mut().editor.enter_show_mode();
    settle(&mut h);

    // First B turns blackout on; repeated B events do nothing.
    press_key(&mut h, Key::B, false);
    for _ in 0..8 {
        press_key(&mut h, Key::B, true);
    }
    h.run_steps(2);
    assert!(h.state().editor.project.blackout);

    // First Space fires one GO; repeats do not skip cues.
    press_key(&mut h, Key::Space, false);
    for _ in 0..8 {
        press_key(&mut h, Key::Space, true);
    }
    h.run_steps(2);
    assert_eq!(h.state().editor.cues.current, Some(0));

    // Held Escape counts as one press and never exits show mode.
    press_key(&mut h, Key::Escape, false);
    for _ in 0..8 {
        press_key(&mut h, Key::Escape, true);
    }
    h.run_steps(2);
    assert!(h.state().editor.show_mode);
}

#[test]
fn new_show_defaults_go_guard_to_0_3_while_old_toml_keeps_0_0() {
    assert!((Project::default().go_guard - DEFAULT_GO_GUARD).abs() < 1e-9);
    assert!((DEFAULT_GO_GUARD - 0.3).abs() < 1e-9);
    let old = "schema_version = 2\nname = \"old\"\n";
    let (loaded, _) = Project::from_toml_repaired(old).unwrap();
    assert!((loaded.go_guard - 0.0).abs() < 1e-9);
}

#[test]
fn b_and_h_in_text_box_do_not_trigger_blackout_or_hands() {
    let mut h = harness(Editor::new(demo_project(), None));
    h.state_mut().editor.enter_show_mode();
    h.run_steps(2);
    // H toggles hands off in show mode.
    press_key(&mut h, Key::H, false);
    h.run_steps(2);
    assert!(!h.state().editor.hands_enabled());
    // B still blacks out while hands are off.
    press_key(&mut h, Key::B, false);
    h.run_steps(2);
    assert!(h.state().editor.project.blackout);
    // Leaving show mode and editing: typing in palette keeps B as a letter.
    h.state_mut().editor.exit_show_mode();
    h.state_mut().editor.project.blackout = false;
    h.state_mut().panels.palette.open = true;
    h.state_mut().panels.palette.query.clear();
    h.run_steps(2);
    h.input_mut().events.push(egui::Event::Text("b".into()));
    press_key(&mut h, Key::B, false);
    h.run_steps(2);
    assert!(!h.state().editor.project.blackout);
}

#[test]
fn blackout_holders_and_fader_coercion_protect_person_blackout_and_teaching() {
    let mut p = demo_project();
    p.camera.hand_signs_may_blackout = true;
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Fist,
        },
        "/show/blackout",
        MidiMode::Fader,
    );
    p.camera.map.learn(
        CamKey::Zone {
            zone: "door".into(),
        },
        "/show/blackout",
        MidiMode::Switch,
    );
    let mut a = app(Editor::new(p, None));

    // Coerced fader at 0.01 leaves wall lit; at 1.0 blacks out; at 0.0 lifts (even while teaching).
    a.camera_events(&seen_gesture(Gesture::Fist, 0.01));
    assert!(!a.editor.project.blackout);
    a.camera_events(&seen_gesture(Gesture::Fist, 1.0));
    assert!(a.editor.project.blackout);
    // Start teaching while fist holds blackout; letting go still lifts it.
    a.editor.cam_learn = Some(lumap_core::camlearn::CamLearn::new(
        "/cue/go",
        MidiMode::Button,
        false,
    ));
    a.camera_events(&seen_gesture(Gesture::Fist, 0.45));
    assert!(a.editor.project.blackout, "0.45 dip keeps blackout on");
    a.camera_events(&seen_gesture(Gesture::Fist, 0.0));
    assert!(
        !a.editor.project.blackout,
        "release while teaching lifts blackout"
    );
    a.editor.cam_learn = None;

    // Person presses B: sign/zone and camera stop never lift it.
    a.editor.toggle_blackout(1.0);
    assert!(a.editor.project.blackout);
    a.camera_events(&seen_gesture(Gesture::Fist, 1.0));
    a.camera_events(&seen_gesture(Gesture::Fist, 0.0));
    assert!(a.editor.project.blackout);
    a.camera_events(&seen_zone("door", 0.9));
    a.camera_events(&seen_zone("door", 0.0));
    assert!(a.editor.project.blackout);
    let mut gone = seen_zone("door", 0.9);
    a.let_go(&mut gone);
    assert!(a.editor.project.blackout);

    // MIDI fader tied to /show/blackout coerces to switch.
    let mut map = lumap_core::midimap::MidiMap::default();
    let cc = MidiKey::Cc {
        channel: 0,
        controller: 1,
    };
    map.learn(cc, "/show/blackout", MidiMode::Fader);
    assert_eq!(
        map.translate(&MidiEvent { key: cc, value: 1 })[0].value,
        ParamValue::Bool(false)
    );
    assert_eq!(
        map.translate(&MidiEvent {
            key: cc,
            value: 100
        })[0]
            .value,
        ParamValue::Bool(true)
    );
}

#[test]
fn hand_signs_never_record_and_auto_tick_blackout_only_for_old_shows() {
    let mut p = demo_project();
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::OpenPalm,
        },
        "/record/toggle",
        MidiMode::Button,
    );
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Fist,
        },
        "/show/blackout",
        MidiMode::Switch,
    );
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::ThumbsUp,
        },
        "/camera/hands",
        MidiMode::Switch,
    );
    p.rules.push(Rule {
        id: "r-rec".into(),
        name: "Rec".into(),
        enabled: true,
        trigger: RuleTrigger::HandGesture {
            gesture: "point".into(),
        },
        conditions: Vec::new(),
        run_during_show: false,
        actions: vec![RuleAction::Param {
            address: "/record/start".into(),
            value: ParamValue::Bool(true),
        }],
        cooldown_seconds: 0.0,
    });

    // New show has hand_signs_may_blackout = false: fist does not black out.
    let mut a = app(Editor::new(p.clone(), None));
    assert!(!a.editor.project.camera.hand_signs_may_blackout);
    a.camera_events(&seen_gesture(Gesture::Fist, 1.0));
    assert!(!a.editor.project.blackout);

    // Record tie is blocked and warns once.
    a.camera_events(&seen_gesture(Gesture::OpenPalm, 1.0));
    assert!(!a.editor.recording);
    assert!(a
        .editor
        .status
        .contains("Hand signs no longer start a recording"));
    a.editor.status.clear();
    a.camera_events(&seen_gesture(Gesture::OpenPalm, 0.0));
    a.camera_events(&seen_gesture(Gesture::OpenPalm, 1.0));
    assert!(!a
        .editor
        .status
        .contains("Hand signs no longer start a recording"));

    // Record automation on hand gesture is blocked too.
    a.camera_events(&seen_gesture(Gesture::Point, 1.0));
    assert!(!a.editor.recording);

    // Hands off stops signs, and a sign cannot turn /camera/hands back on.
    a.editor.set_hands_enabled(false, 2.0);
    a.camera_events(&seen_gesture(Gesture::ThumbsUp, 1.0));
    assert!(!a.editor.hands_enabled());

    // Old show TOML omitting hand_signs_may_blackout opens with it ticked.
    let toml = p.to_toml().unwrap();
    assert!(!toml.contains("hand_signs_may_blackout"));
    let (loaded, _) = Project::from_toml_repaired(&toml).unwrap();
    assert!(loaded.camera.hand_signs_may_blackout);
}

#[test]
fn hands_off_camera_stop_keeps_blackout_and_says_wall_still_dark() {
    let mut p = demo_project();
    p.camera.hand_signs_may_blackout = true;
    p.camera.map.learn(
        CamKey::Gesture {
            gesture: Gesture::Fist,
        },
        "/show/blackout",
        MidiMode::Switch,
    );
    let mut a = app(Editor::new(p, None));
    a.camera_events(&seen_gesture(Gesture::Fist, 1.0));
    assert!(a.editor.project.blackout);

    // Hands switched off and camera stops because it only watched signs.
    a.editor.set_hands_enabled(false, 2.0);
    let mut gone = seen_gesture(Gesture::Fist, 1.0);
    a.let_go(&mut gone);

    assert!(a.editor.project.blackout, "wall stays dark");
    assert!(
        a.editor.status.contains("Hands off"),
        "status={}",
        a.editor.status
    );
    assert!(
        a.editor.status.contains("The wall is still dark"),
        "status={}",
        a.editor.status
    );
    assert!(a.editor.status.contains('B'), "status={}", a.editor.status);
}

#[test]
fn hand_sign_master_fader_does_not_jump_on_hands_off_or_camera_stop() {
    for (min, max, initial) in [(0.0_f64, 1.0_f64, 0.72_f64), (1.0_f64, 0.0_f64, 0.0_f64)] {
        let mut p = demo_project();
        p.master = initial;
        let mut map = p.camera.map.clone();
        map.learn(
            CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            "/show/master",
            MidiMode::Fader,
        );
        map.mappings[0].min = min;
        map.mappings[0].max = max;
        p.camera.map = map;
        let mut a = app(Editor::new(p, None));

        let sign_value = if min < max { initial } else { 1.0 - initial };
        a.camera_events(&seen_gesture(Gesture::OpenPalm, sign_value));
        assert!(
            (a.editor.project.master - initial).abs() < 1e-6,
            "range {min}..{max}: master={}",
            a.editor.project.master
        );

        // Camera stop with hands still on: Master stays unchanged.
        let mut gone = seen_gesture(Gesture::OpenPalm, sign_value);
        a.let_go(&mut gone);
        assert!(
            (a.editor.project.master - initial).abs() < 1e-6,
            "range {min}..{max} camera stop jumped master to {}",
            a.editor.project.master
        );

        // Hands off then camera stop: Master stays unchanged.
        a.camera_events(&seen_gesture(Gesture::OpenPalm, sign_value));
        a.editor.set_hands_enabled(false, 2.0);
        let mut gone = seen_gesture(Gesture::OpenPalm, sign_value);
        a.let_go(&mut gone);
        assert!(
            (a.editor.project.master - initial).abs() < 1e-6,
            "range {min}..{max} hands-off jumped master to {}",
            a.editor.project.master
        );
    }
}

#[test]
fn pointer_move_and_key_in_editor_window_wake_dimmed_room_not_empty_repaint() {
    use crate::editor::state::ambient_presence::PresenceReading;
    use lumap_core::presence::{PresenceConfig, PresenceState};
    use lumap_core::project::Piece;

    for use_key in [false, true] {
        let mut p = demo_project();
        // Keep the headless fake camera unattached so its worker thread cannot feed a real
        // frame at wall-clock t ~ 0.1 s behind the synthetic timestamps below.
        p.camera.device = "no-such-camera".into();
        p.ambient.pieces = vec![Piece::new("art", &p.surfaces[0].id, &p.sources[0].id)];
        p.ambient.enabled = true;
        p.ambient.level = 0.65;
        p.ambient.presence = PresenceConfig {
            enabled: true,
            rest_after_secs: 10.0,
            dark_after_secs: 25.0,
            rest_level: 0.2,
            fade_secs: 4.0,
            wake_secs: 0.4,
            ..PresenceConfig::default()
        };
        let mut h = harness(Editor::new(p, None));
        let nobody = Some(PresenceReading::default());
        // Seed presence in the past relative to wall-clock `sources.time()` so `h.run_steps`
        // (which feeds wall-clock time on the missing camera) moves time monotonically forward.
        let base = h.state().editor.sources.time() - 50.0;
        h.state_mut().editor.feed_presence(base, nobody);
        h.state_mut().editor.feed_presence(base + 15.0, nobody);
        assert_eq!(h.state().editor.presence_state(), PresenceState::Resting);

        // Empty repaint frames never wake the room. (The headless app has no camera stream,
        // so `run_steps` triggers a gap whose settle window we advance past before reading.)
        h.run_steps(2);
        let after_empty = h.state().editor.sources.time();
        h.state_mut()
            .editor
            .feed_presence(after_empty + 0.1, nobody);
        h.state_mut()
            .editor
            .feed_presence(after_empty + 3.0, nobody);
        h.state_mut()
            .editor
            .feed_presence(after_empty + 3.2, nobody);
        assert_eq!(h.state().editor.presence_state(), PresenceState::Resting);
        assert!(!h.state().editor.presence.at_controls);

        // One real pointer move or key press in the editor window wakes it smoothly.
        if use_key {
            press_key(&mut h, Key::Space, false);
        } else {
            h.input_mut()
                .events
                .push(egui::Event::PointerMoved(egui::pos2(40.0, 40.0)));
        }
        h.run_steps(1);
        let after_input = (after_empty + 3.2).max(h.state().editor.sources.time());
        h.state_mut()
            .editor
            .feed_presence(after_input + 0.1, nobody);
        h.state_mut()
            .editor
            .feed_presence(after_input + 3.0, nobody);
        h.state_mut()
            .editor
            .feed_presence(after_input + 3.2, nobody);
        assert!(h.state().editor.presence.at_controls);
        assert_eq!(h.state().editor.presence_state(), PresenceState::Greeting);
        // Advance one fade step so level_scale rises smoothly without jumping to full.
        h.state_mut()
            .editor
            .feed_presence(after_input + 3.7, nobody);
        let eased = h.state().editor.presence_look().level_scale;
        assert!(
            eased > 0.2 && eased < 0.5,
            "use_key={use_key}: eased={eased}"
        );
    }
}
