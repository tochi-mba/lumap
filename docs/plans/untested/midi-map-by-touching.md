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

## Second reading 2026-12-22

Read, not built. The rule was written again as a small Python model of `touch.rs` and run over
sequences of messages; the table is that model's output, not lumap's.

| Fader, value | Before this reading | Now |
|---|---|---|
| slow up 10 to 127, value 0.5 | waits, then follows | the same |
| slow down from 127, value 0.5 | 0.004 brighter where they met | never brighter |
| slow down from 50, value 0.8 | dims at 49 | dims at 48: one step later |
| fast pull 127, 90, 40, 0, value 1 | 0.71, 0.31, 0 | the same |
| 90, 40, 0 as the first messages, value 1 | 1, 0.31, 0 | the same |
| rests: 50, 49, 50, 49, value 0.8 | **drops to 0.39 by itself** | stays 0.8 |
| rests: 50, 51, 50, 49, value 0.8 | **drops to 0.39 by itself** | **still drops to 0.39** (51 to 49 is two steps) |
| 120, 60, a cue raises 0.2 to 0.9, then 61, 60 | drops to 0.47 | stays 0.9 |
| rests at 1, pulled to 0, value 0.8 | 0 | **stays 0.8** (one step is all there is) |
| first message is 0, value 0.8 | stays 0.8 | stays 0.8 |
| one push 10 to 127, value 0.5 | 1.0 (up 0.5; the fader went up 0.92) | the same: the rule allows it |
| range 0.2 to 0.8, value 0, pushed up | **jumps to 0.2** | 0.005 a step, 0.6 at the top, 0 again at the bottom |
| upside down (1 to 0), value 0.8 | the light's direction, right | the same |
| two faders on one value, the first one elsewhere, value back where it left it | **0.5 to 0.8 at a touch** | waits |
| one fader on two values | each waits for itself | the same |

20,000 random runs of 60 messages, ranges short and upside down, values changed meanwhile: the light
rose by at most the fader's own movement plus one step (it was up to 111 steps more). 10,003 random
pulls to the dark end reached 0 except where the whole pull was one step.

Fixed in `touch.rs` and its users:

- The lead's (a): two steps down from the highest place (`CLEAR_PULL`), measured from where the fader
  goes below the value, in the light's direction. The words "or pull it down to dim" are not shown
  when fewer than two steps are left.
- The lead's (b): brighter by at most the fader's own movement. A fader above its value because of its
  range goes up and down with it by steps.
- A fader has hold only while it stands where it left the value too, so another fader, undo or a new
  range cannot hand it a jump.
- `is_light_level` gains a source's `peak`, `image_peak`, `intensity` and `glow`, and the brightness of
  the room lamp and of each lamp. Not in it: colours (`/source/<id>/color/*`, `/lightbar/r|g|b`),
  `/ambient/presence/rest_level` and `/ambient/last_light/glow` (levels for later), rates, fade times.
- The first time a fader waits after the port is opened, the status line (and so the message in the
  corner) says it, for old shows too.

Read and right: Blackout from a pad is a switch and never passes this rule; nothing of the refusal of
recording by MIDI is left (`/record/*` from OSC is refused in `run_osc` only); no type that is written
to the show file changed, so the current release opens a show saved here. The three tests changed by
the writer expect the rule. This reading changed one more
(`a_control_is_learned_with_a_range_and_forgotten_alone`): the same place sent again after the range is
turned round is no movement, so the test moves the fader.

Not changed: a pad's strength mapped as a fader still jumps (it has no place); a fader that trembles
stops a timed Master fade, as any message from it does.

For the lane, first: `cargo check -p lumap-core -p lumap-control -p lumap-session -p lumap-app --all-features --all-targets`,
then `cargo nextest run -p lumap-core --all-features -E 'test(/midimap/)'`. Most likely not to compile:
`Touch::patches` (the tuple in `if let`), `say_a_fader_waits` (`?` inside `find_map`), the random test
`no_message_raises_the_light_by_more_than_the_fader_went_up` (casts). To make again: `cargo xtask docs`.

### The lead's decisions after the second reading

`CLEAR_PULL` is 3 steps, there is no exception at the end of the travel, and the first message after
the port is opened never sets a value a fader has to meet. The table above was made with 2 steps;
these rows are different now: 50, 51, 50, 49 stays at 0.8; a slow pull from 50 dims at 47; a fader at
2 or lower pulled to 0 does nothing.

The model again. The same 20,000 random runs: the light rose by at most the fader's own movement plus
one step. Of 10,003 random pulls to the dark end 4 did not reach 0, each a pull of under three steps.

Tremble of one step either way, 200 messages at every place from 0 to 127, for the values 0, 0.1, 0.3,
0.5, 0.8 and 1, on the ranges 0 to 1, 1 to 0 and 0.2 to 0.8 (2,304 runs): **nothing changed where the
fader rests more than three steps from its value.** At the 3 or 4 places beside the value it does
change, by at most three steps: there the fader has met the value and follows its own tremble, as any
fader that has hold does. So "never changes" is not met at those places.

That run found one more fall, fixed here: a range that ends below the light (0.2 to 0.8, Master at 1).
A fader trembling at the top of it "met" the value there and dropped the wall to 0.8 by itself. Now
only a pull takes hold there, and the row says "To dim, pull it down: the value is above this fader's
range". Two tests expected the drop on a push up and now pull first
(`a_control_is_learned_with_a_range_and_forgotten_alone`, and the ranged fader in
`ui_tests/control_tests.rs`).

### For the next reader

Mine, all in `crates/lumap-core/src/midimap/touch.rs`: `patches` (line 138), `follows`
(169: hold, pull, meeting, and the cap on going brighter), `is_pulled`
(208), `landed` (220), `has_hold` (229), `to_meet`
(238), and `MidiMapping::below` (76). In
`crates/lumap-session/src/state/control_midi.rs`: `midi_waits_for` and `say_a_fader_waits`.

How they could still be wrong:

1. **Hold is lost or kept wrongly around `landed`.** `follows` writes the hold with `kept: None` and
   only `landed` completes it. If a message is accepted and `landed` is not reached, or the show keeps
   another number than `get_param` gives back, the fader falls out of hold and stops in a hand.
2. **`tops` is only looked at when a message comes.** A value moved by a cue between two messages is
   seen late: the highest place is then from before the move. I reasoned that it is never more than two
   steps above the fader while it waits; if that is false, a move up or a tremble could count as a pull.
3. **The cap when the fader stands above its value** (range starts above it, or a value the show
   clamps, such as a range up to 2 on Master). There it goes by steps from where the light is, not by
   place. Look for a way it could climb without the fader ending higher, or stay lit with the fader at
   the bottom.
