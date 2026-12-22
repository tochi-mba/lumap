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
room may have moved or be in the way, and no surface moves.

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

## Second reading

Read by a second agent on 2026-12-22; nothing built or run in Rust. Numbers below are from the
writer's Python port, run again.

**The changed assertion (trust at 0.6 with a move under a pixel): agreed, with a cost.** It came
in 9de3de7a, whose message limits the refusal to "a camera move of a pixel or more" and gives no
reason for trusting a smaller one; ADR 0009 gave none either. It is not a regression for a room
where nothing moved: `evaluate_projector_fit` answers *Unchanged* from the dots (under a camera
pixel RMS, everything read in place) before it looks at trust, and `finish_white_black` does the
same. In drawn rooms with more noise, less paint contrast and less light, all 20 unmoved checks
that got a camera answer said *Unchanged* before and after, at scores down to 0.52.
What changes in a dim, plain room (scores 0.6 to 0.75):

- A projector that really was bumped, and was put back rightly before, is now refused: in ten
  bumped trials (five in plain rooms, five in dim noisy ones) five were put back before, one now.
- An unmoved room with a few badly misread dots (RMS over a camera pixel) said *Unchanged* and now
  says it cannot tell. Read from the code, not drawn.

Both refuse; neither moves a picture. How often a real room scores under 0.75 is not known.

**Only refuses more: proved.** `Repaired` needs a trusted camera or a camera shift of a pixel.
Every camera trusted now was trusted before with the same homography and shift, and reaches the
same code. One no longer trusted is read as still, and from that only *Unchanged*, *ObjectMoved*
with no projector move, or *ScanAgain* follow. (*Unchanged* or *ObjectMoved* can now stand where a
wrong repair stood.) `carry` acts on `Repaired` only.

**The 95 % runs:** 19 of 20 and 20 of 20 in the port, the same as without the change: no trial
has a score under 0.75 with a move under a pixel, and every knocked camera wins all 17 tiles. The
first run has no trial to spare (its trial 19, a cabinet, says scan again), so any difference
between port and Rust can fail it.

**The vote:** a tile is an eighth of the longer side (40 px at 320, 240 px at 1920); it answers
with a quarter of its samples left by the mask and a high-pass RMS of `min_signal` (1 grey level)
in the scan; others do not vote; fewer than four voters refuse. A bare wall never gets that far
(`unmeasured`). A plain wall with a poster across four tiles still passes; one whose only texture
lies in one to three tiles now has a knocked camera refused that was carried before.

**Callers:** the changed functions are private to `realign`; only *Put it back* and
`realign_after_bump_white_black` (no caller in the app) reach them. Projector Follow, the drift
check and `/lab/projector_check` are unchanged. With somebody over about 63 % of the picture
(box 40, 20 to 290, 165) the camera gets no answer at all and the verdict stays *ScanAgain*, by
the older message, so the test in `looks-wrong-realign-two-photos` still holds.

**Fixed:** the message said as a fact that something big had moved, which is false in a dim,
plain room. It now says "may have moved or be in the way ..., or the room is too dim or plain to
check"; the app test, `docs/rig/alignment.md` and this file follow.

**For the lane to watch, by risk**

1. `what_moved_is_named_right_in_95_percent_of_rooms_first_twenty`: exactly 19 in the port.
2. `a_camera_move_that_cannot_be_trusted_changes_nothing_and_says_what_to_do`: 0.609 and 1.36
   camera pixels in the port, 10 of 14 tiles. The old code refused this too: only the
   words fail without the change, so it does not prove the vote.
   `a_cabinet_moved_by_a_little_never_moves_the_picture` does (at most 7 of 17 tiles won).
3. The bumped white and black bench test still passes the vote (13 of 13 in the port).
4. Compiling: `estimate_camera_move`'s tuple of `(EccResult, &Gray, &Gray, Option<&[bool]>)`
   over two `match` arms. Read as right.
5. `cargo xtask docs`: `docs/rig/alignment.md` changed, and its page under `site/docs/` is stale.

Not confirmed: real photos (a camera's gamma leaves part of the dots in the mean of the two
photos and lowers the score). On the rig, bump the projector in a dim room and see that it is
still put back; if it is refused, the 0.75 for moves under a pixel is the thing to look at.

Verdict: ready for the lane, with doubts (a bumped projector in a dim, plain room may now be refused; the first rates run has no margin)
