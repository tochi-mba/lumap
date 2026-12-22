//! Learning a knob and what it does afterwards, on the real MIDI card: nothing jumps, an endless
//! knob is told from a fader, Escape stops the learning and no recording is offered.

use super::*;
use crate::editor::panels::steps::midi::{follow_label, follow_name};
use lumap_core::midimap::{parse, Follow};
use lumap_session::state::control_midi::NO_RECORDING;

const KEY: &str = "CC 7 \u{b7} channel 1";

fn on_control() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Perform");
    click(&mut h, "Control");
    h
}

/// What the knob sends, read and handled as the listener's messages are.
fn knob(h: &mut Harness<'static, LumapApp>, value: u8) {
    let event = parse(&[0xB0, 7, value]).unwrap();
    h.state_mut().editor.handle_midi_event(event, 0.0);
    settle(h);
}

fn master(h: &Harness<'static, LumapApp>) -> f64 {
    h.state().editor.project.master
}

#[test]
fn a_learned_fader_says_which_way_to_the_value_and_may_be_told_to_jump() {
    let _settings = settings_guard();
    let mut h = on_control();
    click(&mut h, "Learn fader");
    knob(&mut h, 20);
    knob(&mut h, 40);
    assert_eq!(master(&h), 1.0, "touching it moved nothing");
    let line = "Move the fader up to meet 100 %";
    assert!(h.query_by_label(line).is_some());
    knob(&mut h, 127);
    knob(&mut h, 40);
    assert_eq!(master(&h), 40.0 / 127.0, "it met the value and has it");
    assert!(h.query_by_label(line).is_none());

    // Something else moves Master, and this fader may jump.
    h.state_mut().editor.project.master = 1.0;
    let list = follow_name(KEY);
    h.get_by_role_and_label(Role::ComboBox, &list)
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::ComboBox, &list).click();
    settle(&mut h);
    click(&mut h, follow_label(Follow::Jump));
    assert_eq!(
        h.state().editor.project.midi.mappings[0].follow,
        Follow::Jump
    );
    knob(&mut h, 41);
    assert_eq!(master(&h), 41.0 / 127.0);
}

#[test]
fn an_endless_knob_is_recognised_while_it_is_learned() {
    let _settings = settings_guard();
    let mut h = on_control();
    h.state_mut().editor.project.master = 0.5;
    click(&mut h, "Learn fader");
    for _ in 0..3 {
        knob(&mut h, 1);
    }
    assert_eq!(master(&h), 0.5);
    assert_eq!(
        h.state().editor.project.midi.mappings[0].follow,
        Follow::Turn
    );
    knob(&mut h, 1);
    assert!((master(&h) - 0.51).abs() < 1e-9);
}

#[test]
fn escape_stops_waiting_and_the_next_message_maps_nothing() {
    let _settings = settings_guard();
    let mut h = on_control();
    click(&mut h, "Learn fader");
    assert!(h.state().editor.midi_learn.is_some());
    h.key_press(Key::Escape);
    settle(&mut h);
    assert!(h.state().editor.midi_learn.is_none());
    knob(&mut h, 90);
    assert!(h.state().editor.project.midi.mappings.is_empty());
}

#[test]
fn a_recording_is_not_offered_to_a_controller_and_a_typed_one_is_refused() {
    let _settings = settings_guard();
    let mut h = on_control();
    h.get_by_role_and_label(Role::ComboBox, "Learn target")
        .scroll_to_me();
    settle(&mut h);
    h.get_by_role_and_label(Role::ComboBox, "Learn target")
        .click();
    settle(&mut h);
    assert_eq!(h.query_all_by_label("Record on or off").count(), 0);
    click(&mut h, "Stop the show");
    h.state_mut().panels.midi_address = "/record/toggle".into();
    click(&mut h, "Learn button");
    assert!(h.state().editor.midi_learn.is_none());
    assert_eq!(h.state().editor.status, NO_RECORDING);
}
