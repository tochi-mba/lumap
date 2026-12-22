# The looks' beat: at most three a second, whoever hears it

Written, not built, not run. This is light and people: it is to be built, tested and read by a
second agent before it lands on the shared branch.

## Files changed

- `crates/lumap-session/src/pulse.rs`: `BeatGate`, the one gate every beat passes (it replaces the
  gate in `hear` and the one in `follow_with_live`); `EasedBass`; `silence` and `answer`, the only
  two ways a pulse leaves. No public signature changed.
- `crates/lumap-session/src/pulse_gate_tests.rs`: new, the tests.
- `crates/lumap-session/src/state/editor_ops.rs`: one test, no product code.
- `crates/lumap-sources/src/pulse.rs`: comments on `env`, `bass`, `beat_hit` only.
- `docs/design/looks.md`: one sentence (`cargo xtask docs` has to make the site page again).
- `todo/`: this task and two found on the way.

How it counts: from the frame a beat was *shown* on. A second runs from one beat up to, not
including, the same moment a second later, so beats exactly a third of a second apart are three.
A millionth of a second is allowed for rounding. A beat that comes too soon by a frame or less
(0.034 s) waits for the gate and is shown late; any sooner and it is dropped.

Why the bass is held: following with a time constant `T`, up a tenth and down again takes at least
`2 T ln(0.55 / 0.45)`. `T` = 0.85 s makes that 0.341 s, so four rises span more than a second.

## Tests written

`cargo nextest run -p lumap-session pulse::` runs the first eight and the older ones in `pulse.rs`:

- `a_live_ear_that_hurries_never_beats_the_looks_faster_than_three_a_second` (fails before at 180;
  at 120 it guards that no beat is lost)
- `a_live_ear_that_snaps_to_a_new_tempo_never_beats_too_soon`
- `a_song_handing_over_to_the_live_ear_and_back_never_beats_too_soon`
- `a_beat_does_not_come_back_with_the_sound`
- `a_beat_a_hair_too_soon_on_uneven_frames_is_answered_not_lost` (fails without the wait)
- `sound_that_cuts_in_and_out_never_lifts_the_bass_more_than_three_times_a_second`
- `the_bass_still_reaches_what_is_heard_and_dies_away_to_nothing`
- `a_listened_song_puts_the_looks_beat_on_its_own_beats` (older, changed: it asserted that the bass
  is whole 2 s after a bar line to a millionth, which asks for the step; it now asserts no step at
  the line and 0.98 four seconds on)

`cargo nextest run -p lumap-session music_from_other_apps_never_beats` (real sound samples through
`LiveEar` and `Editor::hear_music`).

The gate, the ease and the made-up clocks of the first tests were written again in Python and run:
closest beats 0.33333 s (0.23 s before for the snap, 0.067 s for the handover, 0.267 s at 180), four
bass rises in no less than 1.1 s. That checks the sums, not the Rust.

## To check by hand in the app

- A fast song (174 to 200 beats a minute) from another app, with a look that moves with the music:
  steady pulses, not a stutter.
- Stop the music: the look settles over a few seconds instead of jumping to full light.

## To check on the real rig

- The same two on the wall, and that a chorus still lifts the look: the bass now takes about two
  seconds to arrive.

## Least sure of

- Whether `LiveEar` locks onto the bare kick drum of the editor test (at least 15 beats are asked
  for in 20 s). If it does not, the made-up sound is what to change, not the gap.
- Whether that editor test fails on the old code: it should, as 179 beats a minute on 10 ms steps
  and 60 frames gives gaps of 19 frames now and then, but it was not run there.
- Clippy: nothing was run.

## Left on the to-do

- `env` still jumps, and light follows it: `loudness-moves-looks-no-faster-than-three-a-second`.
- The room effects have their own ear at four a second: `room-effects-beat-at-most-three-a-second`.
- The promise is for each part of the pulse. A look that adds the beat and the bass, or multiplies
  the bass by more than 1, is covered only by the limiter at the output (`made-things-stay-safe`).

## Changelog line

Looks that move with the music never answer more than three beats a second, also with music from
other apps, and swell and fade smoothly when the sound cuts in and out.
