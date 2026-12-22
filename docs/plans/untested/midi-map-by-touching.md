# midi-map-by-touching: a fader waits until it meets its value; endless knobs and pitch bend work

**Written by reading; nothing was compiled or run. It moves live values, so a second agent reads it
before it is built and tested.** This is part 1 of the to-do's own split. *Map a control* (click
something, move a knob) is part 2 and is not here.

## Files changed

- `crates/lumap-core/src/midimap.rs`: `MidiKey::Bend`, `Follow` (kept in the show, left out when
  usual), `MidiEvent::value` is 16 bits now, no recording among the learn targets.
- `crates/lumap-core/src/midimap/touch.rs` (new): where the faders stand, which have hold, and telling
  an endless knob from a fader.
- `crates/lumap-session/src/state/control_midi.rs`: uses it; refuses to learn for a recording; new
  words while learning. `state/control.rs` (one hunk in `adopt_services`), `state/mod.rs`.
- `crates/lumap-app/src/editor/panels/steps/midi.rs`: the list and the line on a mapped row, Escape.
  `frame.rs`: one call. `control_menus.rs`: *Press it once* sends the control's own top.
- `docs/perform/control.md`, `docs/ordinary-names.txt`, `CHANGELOG.md`. To make again:
  `cargo xtask docs` (`site/docs`).

Existing tests changed, and why: three pinned the jump this to-do names as the fault, so each now
moves the fader to the value first (`a_live_show_keeps_its_mapping_and_says_why_nothing_was_learned`,
`the_last_control_change_is_kept_in_plain_words`, `the_strip_says_what_a_controller_last_did`); one
pinned the old sentence (`midi_learn_and_translation`); two helpers take `u16`; four
`MidiMapping { .. }` got the new field.

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-core --all-features -E 'test(/midimap|rewrite|forget/)'`: meeting from
  below and above, a range upside down, a value the show rounds, pitch bend, both kinds of endless
  knob, telling them apart, letting go of a learned switch, files old and new.
- `cargo nextest run -p lumap-session --all-features -E 'test(/control|perform|midi|delete_typed/)'`:
  `a_knob_moved_to_be_learned_moves_nothing_not_even_what_it_did_before`,
  `a_fader_waits_again_after_the_phone_moved_the_value_unless_it_may_jump`,
  `a_waiting_fader_still_stops_a_timed_master_fade`,
  `an_endless_knob_is_recognised_and_never_throws_the_value_to_an_end`,
  `a_new_control_is_never_given_the_recording`.
- `cargo nextest run -p lumap-app --all-features -E 'test(/midi|control_tests|perform_menu|param_menu|the_strip_says/)'`:
  the four in `ui_tests/midi_touch_tests.rs`, on the real card, with bytes read by `parse` and
  handled by `handle_midi_event`, as the listener's are.

Without the change the values jump, `Follow` and Escape are not there, and the recording is armed.

`cargo clippy -p lumap-core -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## To check by hand in the app

- Learn a slider, move Master on the screen, touch the slider: nothing jumps, the row says which way.
- Escape while it waits, started from the card and from a right-click.
- Blackout from a pad: on with the press, off with the release, as before.

## To check on the real rig

- An endless knob learned with three slow clicks; one that is turned fast; a desk whose faders send
  pitch bend. Learn a pad for a surface's *Visible*: letting go must not hide the surface.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- **Older shows wait too.** A person who pulls Master down in a hurry from a fader that stands
  elsewhere gets nothing until it passes the value. The to-do asks for this default. Blackout is a
  switch and is not touched by any of it.
- **MIDI and the recording.** `a-recording-starts-only-from-a-person` says a MIDI button may go on
  starting one; this task said not to offer it. So new ones are refused and old ones work. For the
  lead.
- Knobs that say "down" as 65 (sign and size) are read as "up". Such a knob needs another setting on
  the controller.
- A pad that switches on and off by itself, learned for a switch other than Blackout: the first press
  after learning does nothing.
- An endless knob turned one click and left is a waiting fader until it is learned again or *Endless
  knob* is chosen. Recognising it is a second undo step.
- A show saved with a pitch bend control does not open in an older lumap (an unknown kind); no schema
  number was raised, since every older file still opens.
- `patches` in `control_midi.rs` borrows `midi_touch` and lends `project` to a closure in one call.
- `accessible_name` on a list made by `from_id_salt`, which the UI test finds by that name.
- Demo's Master is taken to be 1.0 in the tests.

## Left on the to-do

Map mode, the clear-move rule and names instead of numbers, lights back, several devices, starter maps.
