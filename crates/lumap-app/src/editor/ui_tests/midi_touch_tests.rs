//! Learning a knob and what it does afterwards, on the real MIDI card: the wall never jumps
//! brighter, pulling down dims at once, Escape stops the learning.

use super::*;
use lumap_core::midimap::parse;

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
fn a_learned_fader_says_which_way_to_the_value_and_that_down_dims() {
    let _settings = settings_guard();
    let mut h = on_control();
    click(&mut h, "Learn fader");
    knob(&mut h, 20);
    knob(&mut h, 40);
    assert_eq!(master(&h), 1.0, "moving it up raised nothing");
    let line = "Move the fader up to meet 100 %, or pull it down to dim";
    assert!(h.query_by_label(line).is_some());
    knob(&mut h, 38);
    assert_eq!(master(&h), 38.0 / 127.0, "down is followed at once");
    assert!(h.query_by_label(line).is_none());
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
