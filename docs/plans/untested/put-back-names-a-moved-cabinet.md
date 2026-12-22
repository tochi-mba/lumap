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
  and asks the vote before believing a move of a camera pixel or more, or any measure with a
  correlation under 0.75.
- `crates/lumap-vision/src/realign/fit.rs`: at a correlation under 0.75 the projector is not
  moved when the dots show that it stayed (`still_projector`); `CameraMove::not_believed`; the
  reason's words.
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
- `a_pulled_cabinet_that_leaves_the_camera_looking_still_never_moves_the_picture` (two drawn
  rooms, through `realign_from_dot_photos`):
  `cargo nextest run -p lumap-vision a_pulled_cabinet_that_leaves`
- `a_projector_bumped_in_a_dim_plain_room_is_put_back` (five drawn rooms, the same way in):
  `cargo nextest run -p lumap-vision a_projector_bumped_in_a_dim`
- `a_projector_corner_moved_with_three_kept_is_not_a_cabinet_in_that_corner`, one assertion added:
  the same nudge at a correlation of 0.6 is still put back.
- `a_camera_move_believed_only_from_a_room_that_still_looks_like_the_scan` is as it was before
  this change (its assertion had been changed; see the rework below).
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

*Put it back* is much less often misled by a cabinet or another thing that was moved in the room; when it cannot tell what moved, it changes nothing and says why. Something that fills a quarter of the picture or more can still mislead it.

## Second reading

(The rule and the changed assertion it speaks of first are gone since: see the rework below.)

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

## Rework after the second reading

2026-12-22; nothing built or run in Rust. The question: must a correlation under 0.75 be refused
also when the measured camera move is under a camera pixel (rule B), or does the tile vote (rule
A) do it alone? Both, and forms between, were run in the Python port on the same rooms.

- **A**: the vote, for a measured move of a camera pixel or more. **A+B**: as second read.
- **A+V**: the vote is asked at a correlation under 0.75 too, whatever the measured move.
- **A+D**: at a correlation under 0.75 the projector is not moved when at least half the dots
  stayed, spread over the picture, and no one move explains the rest.
- **A+V+D**: what is in the code now.

Wrong repairs, with the largest wrong move in camera pixels (a projector pixel is half of one):

| Rooms where only a cabinet moved | neither | A | A+B | A+V | A+D | A+V+D |
|---|---|---|---|---|---|---|
| 360, by -30 to +60 cm | 150 (9.7) | 0 | 0 | 0 | 0 | 0 |
| 144, not mapped, pulled 30 to 45 cm | 1 (4.3) | **1 (4.3)** | 0 | 0 | 0 | 0 |
| 96 answered of 128, by 0.5 to 5 cm, most of them dim or plain | 27 (2.5) | 0 | 0 | 0 | 0 | 0 |
| 986 answered of 1200, cabinets 0.4 to 1.6 m wide, not mapped, a quarter of the rooms dim or plain | 367 (15.1) | 24 (15.1) | 16 (9.9) | 17 (9.9) | 19 (15.1) | 16 (9.9) |
| 32 from all these rows and 192 more dim or plain rooms, measure under a pixel and under 0.75 | 9 (15.1) | **9 (15.1)** | 0 | 1 (2.9) | 3 (15.1) | 0 |

(150, not 151: one of the 151 named the cabinet and gave a projector move with it, which changes
nothing.)

What must stay right:

| Rooms | neither | A | A+B | A+V | A+D | A+V+D |
|---|---|---|---|---|---|---|
| Rates runs, of 20 and 20 | 19, 20 | 19, 20 | 19, 20 | 19, 20 | 19, 20 | 19, 20 |
| Bumped projector, dim or plain, put back: the reader's ten | 5 | 5 | **1** | 5 | 5 | 5 |
| The same, thirty (those ten and 20 more) | 15 | 15 | **2** | 15 | 15 | 15 |
| Bumped by 0.1 to 0.6 degrees, dim or plain, 200: put back | 49 | 49 | **10** | 49 | 49 | 49 |
| The same bumps in an ordinary room, 100: put back | 48 | 48 | 48 | 48 | 48 | 48 |
| Unmoved, dim or plain, 30: *Unchanged* | 30 | 30 | 30 | 30 | 30 | 30 |

(Of the small bumps, 92 of the 200 and 52 of the 100 are under a camera pixel and say *Unchanged*
with every rule.) The repairs in the thirty rooms are within 1.1 camera pixels of the real bump.

**So A alone is not enough.** A cabinet that moved a little (up to 5 cm) never gave a measure under
a pixel at a low score that did harm: those three said *Unchanged*. The harm comes from one pulled
further: its measure comes out under a pixel, or the camera's search finds nothing better than no
move, and that passes for a still camera. The fit through the dots then moves the picture by 3 to
15 camera pixels.

**And B as it was is too wide.** V and D together stop every wrong repair B stopped in these rooms
and lose none of the repairs A keeps, so B is gone. The assertion that had been changed (trust at
0.6 with a move under a pixel) is what it was on the base again, and
`a_pulled_cabinet_nobody_mapped_never_moves_the_picture` is unchanged and holds by D. V and D
refuse only where B refused, so everything the second reading proved about *only refuses more*
still holds.

What each new test pins, from the port: `a_pulled_cabinet_that_leaves_the_camera_looking_still...`
fails with A alone (8.6 and 15.9 projector pixels wrong; the second room needs V);
`a_projector_bumped_in_a_dim_plain_room_is_put_back` fails with B (five rooms at 0.70 to 0.74, the measure at 0.46 to 0.72 pixels, all the tiles
or all but one won, the repairs within 0.4 projector pixels);
`a_pulled_cabinet_nobody_mapped...` fails without D.

**Least sure of**

- Why the tiles agree in a dim room where nothing moved the camera: reading the photo between its
  pixels, as a small move does, smooths its noise, so nearly every tile matches better. That is
  the port's noise, drawn for each pixel on its own; a real camera smooths and packs its picture.
  If the tiles split there, a bump in a dim room is refused as with B, never moved wrongly.
- A room with fewer than four tiles that have texture, a low score and a measure under a pixel is
  now refused, as with B.
- Wide cabinets still move the picture in 15 of 986 rooms (16 with a small one) with every rule, B
  too: on the to-do.

**On the rig, besides the above:** bump the projector in a dim room and ask *Put it back*; it
should be put back, or refused, never moved to a wrong place.

## Second reading of the rework

Read by another agent on 2026-12-22, who wrote none of it. Nothing built or run in Rust; the
numbers below are from the Python port.

**Checked as a compiler.** The split of `still_projector` (one caller before, two now; the same
tests in the same order, the same count of still dots), `not_believed`, `estimate_camera_move`'s
new return type and both its callers, the tuple over the two `match` arms, `room_vote` against
`high_pass`, `sample_f32_bilinear` and the ECC's own half-pixel places, casts (the workspace allows
the lossy ones), visibility, and every literal of the bench's `Room` and `View` (all in
`rates_tests.rs`). No fault found. No file over 1000 lines (`fit.rs` is the longest, 897), rustfmt clean.

**Only refuses more: holds.** From the code: a camera trusted now was trusted on the base with the
same homography, score and shift. V only turns a trusted camera into an untrusted one, and from
that neither the dots nor `finish_white_black` can answer *Repaired*. D stands in front of the one
projector *Repaired* and can only answer *ScanAgain*. An answer that was *ScanAgain* on the base
can become *Unchanged* or *ObjectMoved* (the dots are now read through a still camera); neither
moves anything. An unmoved room can also go from *Unchanged* to *ScanAgain*.

**Bounds.** `realign/tests.rs` is identical to the merge base. In `rates_tests.rs` no assertion,
seed or bound was changed or removed. The bench's drawing is unchanged for the old tests: with
paint 1 the new `0.5 + (a - 0.5)` gives back `a` exactly for every paint in the room (0.27 to
0.85), and noise 2 is the old noise.

**The two new tests.** Drawn again as Rust draws them, all seven rooms give the stated answer. Two
strains, 20 and 29 draws a room:

| | one pixel in a hundred off by a grey level | all the noise drawn anew |
|---|---|---|
| two pulled cabinets: *ScanAgain* | 40 of 40 | 58 of 58 |
| five bumps in dim rooms: test holds | 100 of 100 | 94 of 145 |

- The cabinet test is robust: at most 7 of 17 tiles are won, 13 are needed.
- The dim test is honest but its rooms were picked. It stands small differences between port and
  Rust, not other noise. Of the 51 that miss, 39 are refused by the rule the base already had (a
  measure of a camera pixel or more under 0.75; none by V or D) and 12 score 0.75 or more, so the
  test's own "not a dim room" check fails; one of those was also 2.2 projector pixels off (limit
  1.5). So "a bump in a dim room is put back" is true of some dim rooms, not of all: the test's
  comment and the ADR now say so.
- **If a room differs in Rust, do not loosen anything**: no threshold, no bound, no seed swapped
  until it passes. Report the room, verdict, score, shift and tile vote. A *Repaired* in the
  cabinet test is a wrong move of the picture: stop, do not land. A *ScanAgain* in the dim test
  errs to the safe side, but the port then does not describe the Rust, and its other numbers need
  a second look.

**Fixed.** The changelog line said *Put it back* is no longer misled, which is false: 16 of 986
drawn rooms still get a wrong repair. It is reworded above; use that one. `docs/rig/alignment.md`
said "a thing that moved does not move the picture": reworded, with Undo named. The ADR now
states the 16 of 986 among its consequences. The dim test's comment, as above. No Rust code changed.

**Could not confirm.** That it compiles; the Rust's own scores; real photos; the vote's time at
1080p. The 95 % runs are 19 and 20 of 20 in the port with this code: the first has no trial to spare.

**For the lane**

```
cargo clippy -p lumap-vision --all-targets -- -D warnings
cargo nextest run -p lumap-vision realign
cargo nextest run -p lumap-vision what_moved_is_named_right
cargo nextest run -p lumap-vision a_pulled_cabinet_that_leaves
cargo nextest run -p lumap-vision a_projector_bumped_in_a_dim
cargo nextest run -p lumap-vision a_cabinet_moved_by_a_little
cargo nextest run -p lumap-session follow
cargo nextest run -p lumap-app put_back
cargo nextest run -p lumap-app a_camera_move_that_cannot_be_trusted
cargo xtask docs
```

It moves light in a room: these must have passed before it lands, not after.

Verdict: ready for the lane, with doubts (the first rates run has no margin; a wide cabinet still gets a wrong repair in 16 of 986 drawn rooms; bumps in dim rooms are put back only in part)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
