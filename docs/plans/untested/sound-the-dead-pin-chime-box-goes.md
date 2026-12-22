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

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run; `rustfmt --check` is clean.

Checked:
- The box was dead. Before the change the field had one writer on screen, one line in `collect_due_pin_clips` that
  set it on settings of its own, and one reader, `step_memory_pin_countdown`, which only its test called.
  `resolve_piece_event_clip` answers `TimerComplete` without looking at the settings. No parameter address, cue,
  OSC, MIDI, lab action or phone script names it.
- Old files. The field keeps its `default = "default_true"`, and is written when false. `sanitised` copies it.
  `parts_lost` finds the same value after a load and a save, so it names nothing.
- `step_memory_pin_countdown` was public in `lumap-core`, but no crate, doc test or benchmark called it.
  `last_pin_remaining` was private and has no user left. `PieceSoundEvent::TimerComplete { is_break: false }` is
  still made by `step_timer` and by the pins.
- The deleted half of the core test exercised only the deleted function, so nothing that is left lost its test.
  The timer half is unchanged.
- `room_audio.rs`: exactly two lines of the base, 634 (`let mut pin_cfg` is `let pin_cfg`) and 636 (gone). Nothing
  else mutated `pin_cfg`. The file goes from 998 lines to 997.
- *Timer & memory-pin cues* is in no test, guide, name list or try-out sheet. *Timer cues* needs no entry in
  `docs/ordinary-names.txt`, because it holds the term cue.
- The kittest fails without the change. It is not empty: *Timer cues* must be there, so the section is open, and
  the box beside it must work. A click on *Room canvas* picks by the piece's place, not its kind, so it picks the
  timer as it does the clock.
- The pin test is a guard: it passes before the change too. It is not empty: the file must hold the `false`,
  `from_toml` must open it, the mixer must be silent before the pin is due, hold one voice with sound in it when
  it is due, and still one a second later. It would catch the field being taken out.

Fixed: nothing.

Doubts:
- *Soft Quartz* in the kittest turns a ticking piece on in the whole app. When a second passes during the test the
  app may open the real sound output, if `ffplay` is there. Harmless to what is asserted.
- `tryout/bedside-dock-winddown-focus-and-pins.md:84` says a bowl; the code plays three rising notes. That line and
  `tryout/spatial-audio-clocks-soundboard-and-gyro.md:71` still say the box *is being removed*.
  `menu-the-dead-gyro-slider-goes` edits the second sheet: after both merges it should say one control, not two.
- `check-docs` wants every italic name to be a string in the code. *Memory-pin countdown chime* is one now only in
  the kittest: whoever deletes that line has to change the notes and the changelog too.
- `CHANGELOG.md` and the 0.16 notes conflict with the same change: keep both lines under one heading.

Nothing here is of the never-written-first kind; the stored field, left on the to-do, is.

Verdict: ready to build.
