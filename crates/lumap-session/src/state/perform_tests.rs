//! The Perform console's own transport: the GO guard, Back, the music's level, and MIDI
//! mappings that are learned with a range and forgotten one at a time.

use super::super::jukebox::Jukebox;
use super::*;
use lumap_core::midimap::{MidiKey, MidiMode};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::project::demo_project;
use lumap_core::soundtrack::{Soundtrack, Track};
use lumap_sources::audio::player::FakeOut;

fn editor() -> Editor {
    Editor::new(demo_project(), None)
}

fn patch(a: &str, v: ParamValue) -> ParamPatch {
    ParamPatch {
        address: ParamAddress::parse(a).unwrap(),
        value: v,
    }
}

fn cc(controller: u8, value: u8) -> MidiEvent {
    MidiEvent {
        key: MidiKey::Cc {
            channel: 0,
            controller,
        },
        value,
    }
}

#[test]
fn a_doubled_go_inside_the_guard_is_ignored_and_said() {
    let mut e = editor();
    for name in ["one", "two", "three"] {
        e.store_cue(name, 0.0);
    }
    // No guard: two presses are two cues, as they always were.
    assert!(!e.go_guard_holds(0.0));
    assert!(e.cue_go_with_countdown(None, 10.0));
    assert!(e.cue_go_with_countdown(None, 10.1));
    assert_eq!(e.cues.current, Some(1));

    e.cue_stop();
    e.cues.current = None;
    e.project.go_guard = 0.5;
    assert!(e.cue_go_with_countdown(None, 20.0));
    assert_eq!(e.cues.current, Some(0));
    assert_eq!(e.last_go, Some(20.0));
    assert!(e.go_guard_holds(20.2));
    assert!(!e.cue_go_with_countdown(None, 20.2), "the doubled press");
    assert_eq!(e.cues.current, Some(0), "the second cue was not skipped to");
    assert_eq!(
        e.status,
        "GO ignored: pressed again within 0.5 s (the GO guard)"
    );
    // OSC, MIDI and the remote come the same way.
    assert!(!e.handle_control(&patch("/cue/go", ParamValue::Bool(true)), 20.3));
    assert_eq!(e.cues.current, Some(0));
    // After the guard GO is GO again; a cue's own GO is never held.
    assert!(!e.go_guard_holds(20.5));
    assert!(e.cue_go_with_countdown(None, 20.6));
    assert_eq!(e.cues.current, Some(1));
    assert!(e.cue_go_with_countdown(Some(2), 20.7), "a named GO");
    assert_eq!(e.cues.current, Some(2));
    assert_eq!(e.last_go, Some(20.6), "only GO of the next cue is measured");
    // At the end of the list there is nothing to GO, guard or not.
    assert!(!e.cue_go_with_countdown(None, 30.0));
    assert_eq!(e.last_go, Some(20.6));
}

#[test]
fn the_command_bus_says_why_a_go_did_nothing() {
    use lumap_core::command::{Actor, Command, CommandEnvelope};
    let go = || CommandEnvelope::new(Actor::Palette, Command::GoCue { id: None });
    let mut e = editor();
    assert_eq!(e.dispatch(go(), 0.0).unwrap_err(), "No next cue");
    e.store_cue("one", 0.0);
    e.store_cue("two", 0.0);
    e.project.go_guard = 1.0;
    assert!(e.dispatch(go(), 1.0).is_ok());
    assert_eq!(
        e.dispatch(go(), 1.2).unwrap_err(),
        "GO held by the GO guard"
    );
    assert_eq!(e.cues.current, Some(0));
    assert!(e.dispatch(go(), 2.5).is_ok());
    assert_eq!(e.cues.current, Some(1));
}

#[test]
fn the_guard_keeps_a_doubled_press_from_skipping_the_countdown() {
    let mut e = editor();
    e.store_cue("one", 0.0);
    e.project.countdown.enabled = true;
    e.project.countdown.seconds = 10.0;
    e.project.go_guard = 1.0;
    assert!(e.cue_go_with_countdown(None, 5.0));
    assert!(e.countdown.is_some());
    assert!(!e.cue_go_with_countdown(None, 5.3));
    assert!(e.countdown.is_some(), "it still counts");
    assert_eq!(e.cues.current, None);
    // GO NOW, once the guard has passed.
    assert!(e.cue_go_with_countdown(None, 6.5));
    assert!(e.countdown.is_none());
    assert_eq!(e.cues.current, Some(0));
}

#[test]
fn back_goes_to_the_cue_before_the_live_one() {
    let mut e = editor();
    for name in ["one", "two", "three"] {
        e.store_cue(name, 0.0);
    }
    assert!(!e.cue_back(1.0), "nothing has gone yet");
    assert_eq!(e.status, "Back: already at the first cue");
    assert!(e.cue_go(2, 2.0));
    assert!(e.cue_back(3.0));
    assert_eq!(e.cues.current, Some(1));
    assert!(e.handle_control(&patch("/cue/back", ParamValue::Bool(true)), 4.0));
    assert_eq!(e.cues.current, Some(0));
    assert!(!e.handle_control(&patch("/cue/back", ParamValue::Bool(true)), 5.0));
    assert_eq!(e.cues.current, Some(0));
    // GO carries on from where Back left the list, and Back is never held by the guard.
    e.project.go_guard = 2.0;
    assert!(e.cue_go_with_countdown(None, 6.0));
    assert_eq!(e.cues.current, Some(1));
    assert!(e.cue_back(6.1));
    assert_eq!(e.cues.current, Some(0));
    // Back during a countdown calls it off.
    e.cue_stop();
    e.cues.current = None;
    e.last_go = None;
    e.project.countdown.enabled = true;
    e.project.countdown.seconds = 10.0;
    assert!(e.cue_go_with_countdown(None, 50.0));
    assert!(e.countdown.is_some());
    assert!(!e.cue_back(51.0));
    assert!(e.countdown.is_none());
}

#[test]
fn the_music_level_is_a_live_parameter_the_songs_follow() {
    let out = FakeOut::new(0.0);
    let mut e = editor();
    e.jukebox = Jukebox::new(Arc::new(out.clone()));
    e.project.soundtrack = Soundtrack {
        crossfade: 0.0,
        length: None,
        tracks: vec![Track {
            path: "a.flac".into(),
            title: String::new(),
            seconds: 60.0,
        }],
    };
    e.store_cue("one", 0.0);
    assert!(e.handle_control(&patch("/music/volume", ParamValue::Number(0.5)), 0.0));
    assert_eq!(e.project.music_volume, 0.5);
    assert!(e.cue_go(0, 1.0));
    out.set_now(1.0);
    e.tick_cues(1.0);
    let started = out.started();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].play.volume, 0.5, "the song starts at the level");
    // Moved while it plays: this player can change a playing song, so it does at once.
    assert!(e.handle_control(&patch("/music/volume", ParamValue::Number(0.2)), 2.0));
    out.set_now(2.0);
    e.tick_cues(2.0);
    assert_eq!(out.volume_changes(), [0.2]);
    assert!(!e.jukebox.volume_waits());
    assert_eq!(e.jukebox.volume(), 0.2);
    // The same level again sends nothing more.
    out.set_now(3.0);
    e.tick_cues(3.0);
    assert_eq!(out.volume_changes(), [0.2]);
}

#[test]
fn a_control_is_learned_with_a_range_and_forgotten_alone() {
    let mut e = editor();
    e.arm_midi_learn_ranged("/show/master", MidiMode::Fader, 0.2, 0.8);
    assert_eq!(e.midi_learn_range, Some((0.2, 0.8)));
    e.handle_midi_event(cc(7, 0), 0.0);
    assert_eq!(e.status, "mapped");
    assert_eq!(
        e.midi_learn_range, None,
        "the range was for that control only"
    );
    let m = &e.project.midi.mappings[0];
    assert_eq!((m.min, m.max), (0.2, 0.8));
    e.handle_midi_event(cc(7, 127), 0.0);
    assert!((e.project.master - 0.8).abs() < 1e-9);
    e.handle_midi_event(cc(7, 0), 0.0);
    assert!((e.project.master - 0.2).abs() < 1e-9);

    // A second control on the same address, the whole way; then a third thing.
    e.arm_midi_learn("/show/master", MidiMode::Fader);
    e.handle_midi_event(cc(8, 0), 0.0);
    e.arm_midi_learn("/show/blackout", MidiMode::Switch);
    e.handle_midi_event(cc(9, 0), 0.0);
    assert_eq!(e.project.midi.mappings.len(), 3);
    assert_eq!(
        (
            e.project.midi.mappings[1].min,
            e.project.midi.mappings[1].max
        ),
        (0.0, 1.0)
    );

    // Forgetting the first leaves the second control of the master mapped.
    assert!(e.forget_midi(0));
    assert_eq!(
        e.status,
        "Master is no longer on that control. Undo brings it back."
    );
    assert_eq!(e.project.midi.mappings.len(), 2);
    assert_eq!(e.project.midi.mappings[0].key, cc(8, 0).key);
    e.handle_midi_event(cc(8, 127), 0.0);
    assert!((e.project.master - 1.0).abs() < 1e-9);
    assert!(!e.forget_midi(9));
    assert!(e.undo(), "one undo step");
    assert_eq!(e.project.midi.mappings.len(), 3);
    assert!(e.redo());

    // The range of a mapping is changed where it is.
    assert!(e.set_midi_range(0, 1.0, 0.0));
    e.handle_midi_event(cc(8, 127), 0.0);
    assert!(e.project.master.abs() < 1e-9, "upside down");
    assert!(!e.set_midi_range(7, 0.0, 1.0));
    assert!(!e.set_midi_range(0, f64::NAN, 1.0));

    // Cancelling forgets the range that was asked for too.
    e.arm_midi_learn_ranged("/show/master", MidiMode::Fader, 0.3, 0.6);
    e.cancel_midi_learn();
    assert_eq!((e.midi_learn.clone(), e.midi_learn_range), (None, None));
}

#[test]
fn a_live_show_keeps_its_mapping_and_says_why_nothing_was_learned() {
    let mut e = editor();
    e.arm_midi_learn("/show/master", MidiMode::Fader);
    e.handle_midi_event(cc(7, 0), 0.0);
    e.enter_show_mode();
    e.arm_midi_learn("/show/blackout", MidiMode::Switch);
    e.handle_midi_event(cc(9, 127), 0.0);
    assert_eq!(e.status, "not mapped: the show is locked while it is live");
    assert_eq!(e.project.midi.mappings.len(), 1);
    assert!(!e.forget_midi(0));
    assert!(!e.set_midi_range(0, 0.0, 0.5));
    assert_eq!(e.project.midi.mappings.len(), 1);
    // The control that is mapped still plays.
    e.handle_midi_event(cc(7, 0), 0.0);
    assert!(e.project.master.abs() < 1e-9);
    e.handle_midi_event(cc(7, 127), 0.0);
    assert!((e.project.master - 1.0).abs() < 1e-9);
}

#[test]
fn the_last_control_change_is_kept_in_plain_words() {
    let mut e = editor();
    assert_eq!(e.last_patch, None);
    assert!(e.handle_control(&patch("/show/master", ParamValue::Number(0.5)), 0.0));
    assert_eq!(e.last_patch.as_deref(), Some("/show/master = 0.50"));
    assert!(e.handle_control(&patch("/show/blackout", ParamValue::Bool(true)), 0.0));
    assert_eq!(e.last_patch.as_deref(), Some("/show/blackout = true"));
    // A patch nothing takes leaves the last one standing.
    assert!(!e.handle_control(&patch("/no/such/thing", ParamValue::Text("x".into())), 0.0));
    assert_eq!(e.last_patch.as_deref(), Some("/show/blackout = true"));
    // A mapped fader is a controller like any other.
    e.project.midi.learn(
        MidiKey::Cc {
            channel: 0,
            controller: 7,
        },
        "/show/master",
        MidiMode::Fader,
    );
    e.handle_midi_event(cc(7, 0), 0.0);
    assert_eq!(e.last_patch.as_deref(), Some("/show/master = 0.00"));
    assert_eq!(e.last_midi.map(|m| m.value), Some(0));
}
