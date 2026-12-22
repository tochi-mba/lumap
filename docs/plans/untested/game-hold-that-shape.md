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
