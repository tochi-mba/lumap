# put-back-names-a-moved-cabinet

Written 2026-12-22, not built and not run.

What was wrong, beyond what the to-do says: its own fault (the wrong camera move, then a repair)
was already refused for a cabinet pulled 30 to 45 cm, but not for one moved by less. The
correlation of the whole picture stays at 0.75 to 0.95 there, so the dragged camera move was
believed. Found with a Python port of the engine and of the rates bench (not in the repository;
its scores for the pulled cabinet are those CI measured, 0.54 to 0.64). In the port, with a
cabinet moved by -30 to +60 cm in 360 drawn rooms, the picture or the scan was wrongly moved in
151 without the tile vote and in none with it.

## Files changed

- `crates/lumap-vision/src/realign/room_vote.rs` (new): whether three in four of the picture's
  tiles agree that the camera moved.
- `crates/lumap-vision/src/realign.rs`: `estimate_camera_move` returns the `CameraMove` itself
  and asks the vote before believing a move of a camera pixel or more.
- `crates/lumap-vision/src/realign/fit.rs`: a correlation under 0.75 is never trusted, also when
  the measured move is under a camera pixel; `CameraMove::not_believed`; the reason's words.
- `crates/lumap-vision/src/shift.rs`: `sample_f32_bilinear` is `pub(crate)`.
- `crates/lumap-vision/src/realign/{tests,rates_tests}.rs`,
  `crates/lumap-app/src/editor/put_back_tests.rs`: tests.
- `docs/adr/0009-bumped-put-it-back.md`, `docs/rig/alignment.md`.

## Tests written

- `a_cabinet_moved_by_a_little_never_moves_the_picture` (sixteen drawn rooms, through
  `realign_from_dot_photos`; in the port eleven of them fail without the change):
  `cargo nextest run -p lumap-vision a_cabinet_moved_by_a_little`
- `a_pulled_cabinet_nobody_mapped_never_moves_the_picture`:
  `cargo nextest run -p lumap-vision a_pulled_cabinet_nobody_mapped`
- `a_camera_move_believed_only_from_a_room_that_still_looks_like_the_scan`, one assertion
  changed: it asked for trust at correlation 0.6 when the measured move is under a camera pixel,
  which is the fault. The comment there says so. A reviewer should agree to it.
- `a_camera_move_that_cannot_be_trusted_changes_nothing_and_says_what_to_do`:
  `cargo nextest run -p lumap-app a_camera_move_that_cannot_be_trusted`
- Everything near it, the rates runs (their 95 % is untouched) included:
  `cargo nextest run -p lumap-vision realign`, `cargo nextest run -p lumap-session follow` and
  `cargo nextest run -p lumap-app put_back`

## To check by hand in the app

Ask *Put it back* with a chair moved into the picture: the message says something big in the
room has moved or is in the way, and no surface moves.

## To check on the real rig

- Move a cabinet or a chair 10 to 20 cm, touch neither projector nor camera, ask *Put it back*:
  nothing may move.
- Knock the camera, then the projector (`tryout/bump-the-projector-and-put-it-back.md`): both are
  still put back.

## Least sure of

- Every number comes from the port, not from the Rust; the vote's threshold (three in four) is
  from drawn rooms only.
- The app test counts on a person's box giving a correlation between 0.4 and 0.75 (0.61 in the
  port, which chose its own dots); under 0.4 the message is the older "Camera view did not
  match" one and the test's words need another box.
- The change refuses some good repairs: a bumped projector with somebody in part of the picture,
  when that spoils the correlation. The person is told to step out and check again.
- The vote reads each photo's high-pass once more: some time per check at 1080p, on the solve's
  own thread, not measured.

## Left on the to-do

The list at its end: naming the thing in the room's words, the camera's score in the log and
the lab, whether Projector Follow and the drift check need the vote, and a knocked camera
measured a little wrong. No line is needed in a file another crew holds.

## Changelog line

*Put it back* no longer moves the picture when only a cabinet or another big thing in the room was moved; it says so and changes nothing.
