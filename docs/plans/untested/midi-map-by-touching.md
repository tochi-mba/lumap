# midi-map-by-touching: a fader never makes the wall jump brighter, and always dims it at once

**Written by reading; nothing was compiled or run. It moves live values, so a second agent reads it
before it is built and tested.** This is part 1 of the to-do's own split, after the lead's three
decisions. *Map a control* (click something, move a knob) is part 2 and is not here.

The rule. A fader that stands elsewhere than its value waits until it meets it. For a level of light
one move does not wait: pulled down (in value) while below it, the light follows at once.

How a level of light was decided: `Project::is_light_level`, beside `get_param`. It is a number the
renderers multiply the whole picture, one projector's picture or one layer by (read in
`lumap-render/src/scene.rs` and the ambient scene), so lower is darker and 0 is none: Master, a
surface's opacity and level, a projector's brightness and its red, green and blue, the ambient
brightness, the opacity of an ambient piece and of its layers. Contrast and gamma are not: lower can be
brighter. A source's own "brightest" (`peak`) is not in it, being inside the source; it waits.

## Files changed

- `crates/lumap-core/src/midimap.rs`: `patch`, `value_at` and `pressed` taken out of `translate`.
  Nothing new is in the show file.
- `crates/lumap-core/src/midimap/touch.rs` (new): where the faders stand and which have hold.
- `crates/lumap-core/src/project/params.rs`: `is_light_level`.
- `crates/lumap-session/src/state/control_midi.rs`: uses it; the words on the row and while learning.
  `state/control.rs` (one hunk in `adopt_services`), `state/mod.rs`.
- `crates/lumap-app/src/editor/panels/steps/midi.rs`: the line on a mapped row, Escape. `frame.rs`: one
  call.
- `docs/perform/control.md`, `CHANGELOG.md`. To make again: `cargo xtask docs` (`site/docs`).

Existing tests changed, and why: two pinned the jump this to-do names as the fault, so each now sends
one message more first (`a_live_show_keeps_its_mapping_and_says_why_nothing_was_learned`,
`the_last_control_change_is_kept_in_plain_words`); one pinned the old sentence
(`midi_learn_and_translation`).

## Tests written (name, and the exact command that runs them)

- `cargo nextest run -p lumap-core --all-features -E 'test(/midimap/)'`: meeting from below and above,
  dimming at once, what is not light, a range upside down, a value the show rounds, the set of light
  levels, letting go of a learned switch.
- `cargo nextest run -p lumap-session --all-features -E 'test(/control|perform|midi/)'`: the four cases
  on Master, bytes read by `parse` and handled by `handle_midi_event`, as the listener's are:
  `a_fader_below_master_moving_down_dims_at_once`,
  `a_fader_above_master_moving_down_waits_until_it_meets_it`,
  `a_fader_below_master_moving_up_waits_until_it_meets_it`,
  `a_fader_above_master_moving_up_never_raises_it`; and
  `a_knob_moved_to_be_learned_moves_nothing_not_even_what_it_did_before`,
  `what_is_not_light_waits_from_both_sides`, `a_fader_waits_again_after_the_phone_moved_the_value`,
  `a_waiting_fader_still_stops_a_timed_master_fade`, `a_button_can_be_given_the_recording`.
- `cargo nextest run -p lumap-app --all-features -E 'test(/midi|control_tests|perform_menu|param_menu|the_strip_says/)'`:
  the two in `ui_tests/midi_touch_tests.rs`, on the real card.

`cargo clippy -p lumap-core -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets -- -D warnings`

## To check by hand in the app

- Learn a slider, move Master on the screen, touch the slider: up changes nothing and the row says
  which way; down dims at once.
- Escape while it waits, started from the card and from a right-click.
- Blackout from a pad: on with the press, off with the release, as before.

## To check on the real rig

- A real fader far below Master, pulled down in a hurry: the wall must follow from the second message.
- Learn a pad for a surface's *Visible*: letting go must not hide the surface.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- **The first message after lumap starts or the port opens says no direction**, so it dims nothing;
  the second does. A fader sends many, so this should not be felt.
- **A fader that trembles.** Resting below the value it may send one step down by itself, and that dims
  the light to where it stands. The rule asks for this; only real hardware shows how often it happens.
- **Opacity of a dark layer over a bright one**: lower opacity shows more of what is behind it, which can
  be brighter. Opacity is a level of light by the lead's decision, so it still follows down at once.
- **A range that ends above the value** (Master at 0, a fader from 0.2 to 0.8): the bottom end counts as
  meeting it, so the light goes from 0 to about 0.2 there. Without it such a fader could never take hold.
- A very fast push past the value takes hold where the fader is, not where they met.
- A pad that switches on and off by itself, learned for a switch other than Blackout: the first press
  after learning does nothing.
- `patches` in `control_midi.rs` borrows `midi_touch` and lends `project` to a closure in one call.
- Demo's Master is taken to be 1.0 in the UI test.

## Left on the to-do

Map mode, the clear-move rule and names instead of numbers, lights back, several devices, starter maps;
and pitch bend, endless knobs and "may jump", which need a schema bump, a migrate arm and an old-file test.
