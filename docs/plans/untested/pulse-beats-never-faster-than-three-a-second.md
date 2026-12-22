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
other apps and when one show follows another, and what they take from the bass swells and fades
instead of stepping.

## Second reading

Read by a second agent, against the sources and with the sums written again in Python. Nothing was
built. **This is light and people: it must be built and tested before it lands.**

Checked:

- Every writer of the pulse. Only `Editor::hear_music` calls `SourceSet::set_audio_pulse` outside
  tests, with what `follow_with_live` returns; every way out of that is `answer` or `silence`, and
  only `BeatGate::pass` sets `shown`. A seek, a pause, a new song or a switch of source changes only
  what is offered to the gate. The gate's clock counts from an `Instant` set once, so it does not run
  back and `shown` is never in the future. (`PulseFollower::hear` handed a falling `now` by hand
  would show a lit beat whole and hold the next back until the clock catches up; only tests call it
  directly, and it says "rising".)
- 6,000 made-up runs of 700 frames at 30, 60, 144 and uneven rates, with 0.5 s stalls, seeks, tempo
  changes, silences and handovers: 180,239 rises, the closest two 1/3 s apart to 1e-15, four never
  in less than 1 s to 1e-14. By the code the least is 1/3 s less 1e-6, so four rises span at least
  1 s less 3e-6.
- The bass: `2 * 0.85 * ln(0.55 / 0.45)` is 0.341 s. The worst sound that can be made (turned round
  at 0.45 and 0.55) puts four rises in 1.04 s; the test's own cases 1.1 s, largest step 0.038.
- The changed test is honest: with the ease the old assertion is false by design. By hand:
  0.2493 at frame 300, 0.279 at 961, 0.993 at 1199, all inside what is asked. The beat and phase
  assertions in it are untouched.
- `LiveEar` written again in Python and fed the editor test's kick: it locks at 2.3 s on 179.1 and
  snaps at 13.5 s to 127.7. 47 beats answered (15 asked), none too close; the old code has 3 pairs
  too close, down to 0.1 s, so that test does fail without the change.
- Each new test fails on the old code, but for the 120 half of the first one, which guards that no
  beat is lost. The uneven one fails there too (0.329 s).
- As a compiler: signatures, paths, module declaration, lints, formatting. Nothing found.

Fixed:

- One way round the gate: a show opened, a playlist going on, a party starting or ending puts in
  another `Editor` with a fresh gate, while music from other apps plays on, so its first beat could
  come at any distance. `Editor::adopt_services` now carries the follower over (`Copy`), with
  the test `a_show_opened_between_two_beats_keeps_their_distance`.
- `docs/design/looks.md` said the promise covers each look by itself right after the music. It
  does not while `env` moves light, so it says that now. The changelog line claimed the same.

Not covered, and not to be claimed:

- `env`: `loudness-moves-looks-no-faster-than-three-a-second` is what is left of the owner's rule for
  a single look. The bass now takes about 0.6 s to reach a half, and until then `pump` follows
  `env` where a loud bass used to hold it still at once: that task matters a little more now.
- Beat and bass added together (`party` in `door.rs`) are not covered, as the writer says.
- The gate counts from the frame the pulse is made on. The content thread draws a little later, by
  a different amount each frame, so on the wall two beats can be some milliseconds closer than 1/3 s.
- What asks `is_quiet` (the room views, the media widgets) goes on moving for up to 5 s after the
  sound stops.

Likely to break: no test found. No test in `lumap-app` and no golden reads the pulse; the other
assertions on `QUIET` start from a bass of 0.

For the lead, in this order:

    cargo nextest run -p lumap-session pulse::
    cargo nextest run -p lumap-session music_from_other_apps
    cargo nextest run -p lumap-session with_nothing_playing_the_looks_hear_silence
    cargo nextest run -p lumap-session adopt manners room_loops lamps window_remote party music_tests
    cargo nextest run -p lumap-sources pulse
    cargo xtask docs

`cargo xtask docs` changes the site's page for `looks.md`; until then `check-site-docs` fails.

Verdict: ready for the lane, with doubts (it must be built and tested first; the beat's gate holds, but
a single look can still flash with the loudness until the `env` task is done)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes. `cargo nextest run -p lumap-session pulse`: 20 tests run: 20 passed.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
