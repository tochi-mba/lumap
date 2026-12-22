# Hold that shape: the shadow at one moment, and its score

Written 2026-12-22, not built or run. Step 1 of the to-do only: the pure part. There is no game to
start yet, and nothing calls this code.

## Files changed

- `crates/lumap-vision/src/shadow_moment.rs` (new): `ShadowMemory`, `Moment`, `Fit`, `fit`.
- `crates/lumap-vision/src/lib.rs`: one line, `pub mod shadow_moment;`.
- `todo/game-hold-that-shape.md`: what is left, rewritten.

## Tests written

All in `shadow_moment.rs`, run by `cargo nextest run -p lumap-vision shadow_moment`:

- `the_right_pose_scores_in_full_however_late_the_camera_is`: a made camera picture goes through
  `shadow::mask` and `to_projector`; 100 at delays of 0, 0.3 and 1.5 s, under 20 for a crouch.
- `what_is_missing_and_what_spills_over_both_cost`
- `a_moment_the_camera_skipped_is_missed_and_not_guessed`
- `shadows_are_gone_after_two_seconds_and_when_told`

## To check by hand in the app

Nothing yet: no part of the app reaches it.

## To check on the real rig

Nothing yet. Later, with the game: whether a real person's best try scores near 100. A shadow's
soft edge and feet below the picture both cost points, and the score may need to forgive them.

## Least sure of

- 0.15 s as the furthest a picture may be from the count and still be judged. It is a choice,
  not a measurement.
- "Two seconds" is counted back from the newest picture, not from now. If the camera stops, the
  last shadows stay until the caller says `clear()`.
- A camera more than two seconds late still works, because pictures are kept by when they were
  taken; no test covers it.

## Left on the to-do

Steps 2 to 4 there: the light and the wiring, the game with its tile and first outlines, then two
players and the rest. The plain light falls on people, so step 2 was left out on purpose: it is
never written first. The game is not in `GameKind::ALL`, since without that light its tile would
start something that cannot be played.

## Changelog line

None: a person can notice nothing yet.

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was compiled or run in Rust.

Checked, against the source:
- Every name, signature, field and import, the one `pub mod` line, the borrows in `push` and `at`,
  the derives (`Gray` is `Eq`), the workspace lints, `is_none_or` against the 1.95 minimum;
  `rustfmt --check` and `todo.py check` pass.
- The numbers of the four tests by hand, and the first one also with a copy of `polygon_mask`,
  `expected`, `mask` and `to_projector` in Python (not the Rust). The wall is 147, the body 20, so
  the raw mask is the body doubled; its narrowest part is 16 camera pixels, so the 3 by 3 clean-up
  gives it back whole and `to_projector` lands on the pixel it came from. Score 100 at 0, 0.3 and
  1.5 s, answered 0.00, 0.30 and 1.50 s after the count; 0 for the crouch; 56 for arms down.
  Areas 576, 320 and 400 pixels.
- Nothing there does this already: `ShadowCatcher` keeps masks too, but answers for a shadow held
  still for a second, not for a moment.

Judged:
- 0.15 s is sound as a first choice: it is half of the 0.3 s gap that two lost pictures leave at
  ten a second, and the outline holds for a second. A camera slower than about seven pictures a
  second can miss a round after one lost picture, and below about 3.3 it can miss with none lost.
- Counting two seconds from the newest picture is right for a late camera. It is not a promise that
  shadows are gone two seconds after the camera stops; that needs `clear()`.
- A module without a caller is acceptable here: it is pure, it says so, no guide or changelog
  claims it, and the wiring needs the light on people, which is never written first. It is not a
  feature, and the to-do stays open.
- No part of this change is of the never-written-first kind.

Fixed: the module's opening said the masks live only as long as `KEEP_SECS`; it now says who clears
them when the pictures stop. The to-do's step 2 now names two traps of `Seen::taken_secs` (an unknown
delay, a step back when the delay is estimated anew) and the endless not yet of a stopped camera. It
also said the phone lists `GameKind::ALL`; by grep the Game card, the palette and the lab do, and
the phone does not.

Not confirmed: that real delay estimates step back during a round. The code allows it, no test shows
it. The tests give `push` a true time taken, so they say nothing about a wrong delay.

For the lane to watch: clippy on `(area > 0).then(..)` in `fit` (thought clean), and nothing else.

Verdict: ready for the lane, with doubts (the two `taken_secs` traps, for step 2 and not for this one)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
