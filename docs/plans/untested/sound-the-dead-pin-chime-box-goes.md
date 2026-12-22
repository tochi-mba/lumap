# The dead memory-pin chime box goes

Written 2026-12-22, not built or run.

Read before removing: the stored value `memory_pin_countdown_chime` was used in three places. The tick
box wrote it, `collect_due_pin_clips` set it to true on settings of its own (and what makes the sound
never looks at it), and `step_memory_pin_countdown` read it, which only a test called. No parameter
address, cue, lab route or phone page names it.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/piece_audio.rs`: the box is gone. The small heading
  over the two that stay is *Timer cues* (it was *Timer & memory-pin cues*; no pin is set there).
- `crates/lumap-core/src/piece_audio.rs`: `step_memory_pin_countdown` and what it remembered are gone. The
  stored field stays, with a comment that says why.
- `crates/lumap-core/src/piece_audio_tests.rs`: the half of one test that called that function is gone;
  the timer half stays, as `timer_countdown_cues_fire_cleanly`.
- `crates/lumap-session/src/state/room_audio.rs`: the line that set the unread value, and the `mut` it needed.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. Site docs not regenerated: run `cargo xtask docs`.

## Tests written

- `a_timers_sound_card_has_no_box_for_the_memory_pins_chime` (`ui_tests/ambient_widget_tests.rs`):
  fails without the change.
  `cargo nextest run -p lumap-app --all-features -E 'test(/a_timers_sound_card/)'`
- `a_pin_that_is_due_rings_once_whatever_an_older_show_says_of_its_chime`
  (`state/room_audio_end_tests.rs`): guards what must stay the same, so it should pass before the
  change too. `cargo nextest run -p lumap-session --all-features -E 'test(/a_pin_that_is_due/)'`
- `cargo nextest run -p lumap-core -E 'test(/timer_countdown_cues/)'`

## To check by hand in the app

Ambient, put up a Timer & Pomodoro, pick it, open *Piece audio & chimes*, press *Soft Quartz*: under
*Timer cues* there are two boxes.

## To check on the real rig

A wall note with a one-minute timer is heard once when it is due.

## Least sure of

- That a click in the middle of *Room canvas* picks a timer put on `wall-left`, as it does the clock in
  `the_room_canvas_picks_a_piece_not_the_surface_and_its_inspector_edits_it`.
- That nothing else sounds through the test's mixer while the demo show's clock is stepped.

## Left on the to-do

- The stored field. Taking it out makes `parts_lost` name it as lost in every show saved with the box
  off, so it needs a word there or a migration: a show-file change, never written first.
- `docs/ordinary-names.txt`, *Memory-pin countdown chime*: another crew holds the file. The line does
  no harm there.
- The two try-out cards say the box *is being removed*: put them right when this is proved.
