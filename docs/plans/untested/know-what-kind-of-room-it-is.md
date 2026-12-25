# know-what-kind-of-room-it-is

Written 2026-12-22, not built or run. Nothing in the app calls it yet: this is the deciding only.

## Files changed

- `crates/lumap-vision/src/calib/trust.rs` (new): `judge(&Scan) -> Trust`, the enum `Knows` with
  its sentences, `Disagreement`, `FaceSeen`, `Tested`.
- `crates/lumap-vision/src/calib/trust_tests.rs` (new): drawn rooms.
- `crates/lumap-vision/src/calib/mod.rs`: `pub mod trust;`.
- `crates/lumap-vision/src/lens.rs`: `off_one_plane` (`pub(crate)`), from the flat-wall fit and
  the cell count that were there.
- `crates/lumap-vision/src/homography.rs`: `jacobi_smallest_n` is `pub(crate)`.
- `docs/plans/one-scan.md`, `todo/know-what-kind-of-room-it-is.md`.

`doubt.rs` is not touched and needs no line.

## Tests written

All with `cargo nextest run -p lumap-vision calib::trust`:

- `of_100_random_rooms_at_most_2_percent_called_known_have_a_face_over_3_degrees_off` (half the
  rooms have a leaning wall, wrong level edges or a guessed focal length; half of each kind have two
  faces only, and none of those may be `Full`)
- `a_third_face_along_one_of_the_two_does_not_check_the_other`
- `the_halves_of_one_wall_do_not_check_each_other`
- `walls_in_halves_are_known_only_with_a_face_of_a_third_direction`
- `depth_that_is_called_known_is_right_up_to_one_scale`
- `one_flat_wall_is_never_called_known_whatever_rule_and_edges_come_with_it` (40 walls)
- `too_few_readings_say_nothing`
- `without_a_rule_or_with_level_edges_on_one_face_only_the_faces_are_known`
- `two_nearly_parallel_faces_do_not_give_depth`
- `a_face_off_its_own_edges_or_behind_the_camera_is_refused_however_well_it_fits`
- `every_answer_says_something_a_person_can_read`

Also run `cargo nextest run -p lumap-vision lens homography`, whose files changed.

## To check by hand in the app

Nothing yet: no screen shows it.

## To check on the real rig

Nothing yet. Once a scan asks `judge`: aim at one bare wall and see `OneFlatWall`; aim at a corner
of the room and see that it is not.

## Least sure of

- The numbers the tests expect come from a throwaway Python copy of the same equations, run on
  rooms drawn the same way (400 of each kind: every sound room known, none of the faulty ones).
  That copy took the direction noise as given (0.3 degrees) and fitted the two-view rule to the
  readings known to be good. The Rust tests use `find_room_up`, `find_face_level_from_lines` and
  `fit_two_view_rule`, whose behaviour on these rooms was read, not seen.
- How long the test of 100 rooms takes: each room fits the two-view rule (400 draws) and the
  flat wall. If it is too slow, a camera picture of 240 by 135 is the first thing to try.
- `off_one_plane` uses the lens the flat-wall fit finds, not the scan's own.
- The test rooms draw no shadows, no lens bend and no coarse bands.
- `depth_that_is_called_known_...` allows 6 %; the copy's worst was 3 % over 150 rooms.
- See also the end of `## Rework after the second reading`.

## Left on the to-do

- Asking `judge` about a real scan (`scan/room3d.rs`), which needs the faces of
  `planes-that-count-themselves` for more than `OneFlatWall` and `Nothing`.
- The sentence in the scan's result: `crates/lumap-app/src/editor/panels/scan/done.rs` is held by
  the second crew. The line there is `ui.label(trust.knows.says())` with an icon per answer.
- Its UI test, `docs/rig/scan-details.md`, and the ADR (not written here: its number would have
  been guessed while others write theirs).
- `Scan::last_time` from `lenses-remembered`.

## Changelog line

None for a person yet. Internal: lumap-vision can now say how much of a room one scan can know
(`calib::trust`); the app does not use it yet.

## Second reading

Read 2026-12-22 against the source; not built. Every room of the tests was also worked out in a second
Python copy, written apart from the writer's: the same `Rng` and seeds, `find_room_up`,
`find_face_level_from_lines`, the 400 draws and 8 rounds of `fit_two_view_rule`, and all of `judge`.
It is a copy, not the code: its flat-wall fit leaves the lens out and its RANSAC draws differ.

**Why it goes back.** With two faces and wrong level edges on one, `judge` answers `Full`: 59 of 60 such
rooms, every one with a face 11.7 to 24.9 degrees off, and one face's depth against the other's up to
43 % wrong (12 rooms looked at). The equation left over is only up said twice, so it stays under 1
error and the photo-edge test passes. Two walls are the commonest room and a board's edges taken for the
wall's is a fault the test itself names, but `corner` always adds a third face for `Fault::WrongLevel`.
If half of those rooms had two faces, about 16 of 115 called known would be wrong (14 %, where the to-do
allows 2 %). The module's text admits the gap; the enum later stages read does not. To decide: what two
faces with nothing to check their level edges are called. Then draw such rooms in the test; `full >= 80`
and `whole.knows == Full` for seed 4 (two faces) will need another number and seed. The to-do's own table
asks only for the fourth equation, so the plan has the same gap.

Fixed:
- `struct Infinity` had a field `infinity`: clippy's `struct_field_names` (pedantic, private struct,
  four fields) refuses that. It is `Solved` now.
- The to-do said a crease in the photo would show wrong level edges. It cannot: the crease is where
  `(q1 - q2) . r = 0`, whatever `q_inf` is. Corrected, and the gap is now said to block `Full`.
- The module's text now says the answer is still `Full` there, and that depth moves too.

Checked:
- Names, signatures, visibility, borrows and casts of all five Rust files: nothing else found.
- `lens.rs` lines 890 to 899 are the new `off_one_plane` (a blank line after); `homography.rs` line 53
  gained `pub(crate)`. Nothing moved, no body changed. The files are 961 and 992 lines: whoever adds
  to `homography.rs` has 8 lines left.
- The random numbers are `scan_bench::room::Rng` (splitmix64, in this crate, seeded): the same every
  run, no dependency.
- The tests' numbers, in the copy: 99 of 200 rooms known, none wrong, worst 1.1 degrees (asked: at least
  80, at most 2 %); all of 33 or 34 rooms of each fault refused; seeds 1000 to 1009 all known, scale
  within 0.2 % (6 % allowed; 1 % would do); a flat wall's share off the plane is 0 (40 walls); the
  parallel faces' strength is 0.5; seed 3 leaves 47 readings; the seed 4 and leaning cases come out as
  asserted. Wider rooms than the writer drew (15 to 75 degrees, 70 to 130 apart): 59 of 60 known, none
  wrong, so the narrower range hides nothing.
- `DepthUnsureTilt` is reached by a test through `last_time` and the enum is public, so clippy has
  nothing to say of it; no caller can get it yet, and the to-do says so.
- The sentences are plain and ASCII. `Disagrees` alone gives no next step; the to-do has a button for it.

What the lane should watch, once the gap is closed:
- Time. Guessed from the code, not measured: 20 to 45 seconds of processor time for each test of 200, on
  every system. The flat walls all give the same 0, so 40 prove as much as 200. For the random
  rooms 100 would do, with the count of known rooms halved.
- Float comparisons in the tests are on `Option<[f64; 3]>`, which `clippy::float_cmp` should not see.

Verdict: send back (two faces with wrong level edges on one are answered `Full`)

## Rework after the second reading

2026-12-22, not built or run. **The rule now:** depth is `Full` only when, for every face with level
edges, the *other* faces alone find infinity surely (the same two tests, over 5 errors) and that puts
this face within 3 degrees of its own level edges. That takes three level directions. If the others
cannot say it for some face, the answer is the new `FacesUnchecked`, or `DepthUnsureTilt` where last
time's infinity is given and passes its tests. If they say it and a face is off, `Disagrees`.
`FacesOnly` was not used for this: it tells the person that each surface's shape is known, and a
face with wrong level edges has the wrong shape.

Counting three faces is not enough. With a board along one wall and wrong level edges on the *other*
wall, "three level directions, and the equation left over agrees" says `Full` in 117 of 120 rooms.

Numbers from the second reader's Python copy, with the new rule and the test's rooms put in (a copy,
not the code). "Three and agree" is that simpler rule. No room called `Full` by the new rule had a
face over 1.2 degrees off, in any row.

| Rooms drawn | Rooms | Old rule `Full` | Three and agree | New rule `Full` | New rule, the rest |
| --- | --- | --- | --- | --- | --- |
| The test's 100 | 100 | 57 (8 wrong) | 25 | 21 | see below |
| The next 300, drawn the same | 300 | 176 (25 wrong) | 76 | 67 | |
| Two faces, wrong level on one | 120 | 118 | 0 | 0 | 118 unchecked, 1 faces only, 1 refused |
| Three faces, one wrong by 12 to 25 degrees | 120 | 10 | 10 | 0 | 115 refused, 4 unchecked, 1 faces only |
| Three faces, one wrong by 5 to 12 degrees | 120 | 38 | 38 | 0 | 112 refused, 8 unchecked |
| Board along a wall, the other wall wrong | 120 | 117 | 117 | 0 | 117 unchecked, 2 refused, 1 faces only |
| Three faces, sound | 120 | 119 | 119 | 105 | 14 unchecked, 1 refused |
| Three faces, sound, wider angles | 120 | 116 | 116 | 85 | 31 unchecked, 3 refused, 1 faces only |

The test's 100: 51 have a fault (none `Full`), 24 are sound with two faces (all `FacesUnchecked`), 25
are sound with a board (21 `Full`, 4 `FacesUnchecked`: the board is within 9 degrees of a wall). The
old line "at least 80 of 200 known" is gone, because half of those had two faces. The new count comes
from the angles drawn: 14 of the 25 have all three faces 15 degrees or more apart, and at most one of
those may be missed. All 14 are known in the copy. One is allowed because about one sound room in a
hundred is refused when its two-view rule comes out wrong (seed 1047 in the copy); that was so before
and errs the safe way. With about 21 known, "at most 2 %" means none may be wrong.

Tests changed:
- The random-room test, as above, and wrong level edges now fall on any face, not only on the board.
- `without_a_rule_...` asserted `Full` for seed 4 with two faces. That was the fault. It now has a
  board and is `Full`; with the level edges of one wall taken away it is `FacesUnchecked`.
- The other tests that need a known room draw a board. `depth_that_is_called_known_...` looks at the 7
  of its 10 seeds whose faces are 15 degrees apart or more.
- 40 flat walls and 100 rooms, as the second reader advised. The new test adds 12 rooms.

What it costs a person: a plain corner of a room, the commonest scan, no longer gives depth from one
scan alone.

Least sure of:
- Level edges wrong on two faces at once, in a way that agrees, are still not seen. Not drawn.
- The Rust draws other samples for the two-view rule than the copy, so single rooms may differ; the 7
  seeds of the depth test must all be known.
- `FacesOnly` still claims a shape nothing checks (on the to-do).

## Second reading of the rework

Read 2026-12-22 against the source, the whole branch with care for the rework; not built.

**Can a room with a wrong face still be `Full`? Yes, in one way that matters.** The rule asks that the
other *faces* check a face, not that another *direction* does. Two walls that each come as two faces
(a door in a wall is its own face) have four faces and two directions: each half is checked by the other
half. With the same wrong level edges on both halves of one wall, `judge` says `Full`. The module's text
said the rule takes a third level direction; it does not.

Worked out in the earlier Python copy (a copy, not the code), rooms drawn fresh from seeds 5000 on:

| Rooms, 80 of each | `Full` | Of those, a face over 3 degrees off |
| --- | --- | --- |
| Two walls as four faces, sound | 73 | 0 |
| The same, one face wrong by 12 to 25 degrees | 0 | 0 |
| The same, both halves of a wall wrong alike | 71 | 71 (up to 25 degrees) |
| The same, both halves wrong, each by its own angle | 15 | 15 |
| Two walls and a board, two of the three wrong | 2 | 2 (23 degrees) |
| Two walls and a board, one wrong by 3 to 5 degrees | 1 | 1 (3.0 degrees) |
| Two walls and a board, one wall leaning 3 to 8 degrees | 0 | 0 |
| Two walls and a board, the room's up wrong by 5 to 15 degrees | 0 | 0 |

So one wrong face is caught, a wrong up is caught, and two that agree are not. A remedy, tried in the copy
only: in `others_off_deg` leave out, with face `i`, every face whose level ray is within `FACE_OFF_DEG`
of its own (`dot3(a, b).abs() > FACE_OFF_DEG.to_radians().cos()`), and put them all back after the solve.
On 40 rooms of a kind: wrong alike goes from 38 `Full` to 0, wrong apart from 9 to 0, one wrong face is
refused as before, none of the test's 100 rooms or the 12 of the board along a wall changes its answer.
The price: sound walls in halves go from 38 `Full` to 0. Two wrong of three stays (1 of 40).
Not put in here: it changes the rule, it needs its own drawn rooms in the tests, and whoever writes it
should not be the only one to read it. Nothing calls `judge` yet, so no person can meet the gap. It is on
the to-do as a thing to settle before anything reads `Full`.

Fixed (words only, no code):
- The module's text, `FaceSeen::level` (each face's level edges must come from its own lines) and
  `one-scan.md` say the above. The to-do has it as point 6.

Checked:
- `Knows` is matched in one place, `Knows::says`, and that has the new variant; `depth` uses `matches!`
  and is right for it. No other crate names it. The one struct literal of `Tested` ends in `..default()`.
- `others_off_deg`: `Direction3` is `Copy`, so `take` and putting back are fine; the shared borrow for
  `solve` ends before the write; `Option::filter(Solved::sure)` has the right type; `needless_range_loop`
  does not fire, as `planes` is also used whole. The level edges are put back before the early return.
- The casts in the tests are of kinds `Cargo.toml` allows. `rustfmt --check` and `todo.py check` pass.
  Lines: `trust.rs` under 540, `trust_tests.rs` 708, `homography.rs` 992, `lens.rs` 961.
- With no level edges on a third face nothing checks the other two, and the answer is `FacesUnchecked`.
- The new bound in the random-room test is fair, and tighter than the old one. The old asked for 80 of
  about 100 sound rooms; the new asks for 13 of the 14 whose faces are 15 degrees apart or more. The 14 come
  from the drawing (the nearest to the line are 13.8 and 15.1 degrees), no two-face room may be `Full`, and
  with under 50 known "2 %" means none wrong. What it gives up: 11 sound rooms with a board under
  15 degrees are asked nothing, though 7 of them are known in the copy.
- In the copy all of these hold: 14 well apart, none missed, 21 known, worst 1.1 degrees; the board along a
  wall gives no depth in 12 of 12, 3 of them unchecked; 7 of the seeds 1000 to 1009 looked at, all known;
  seed 4's whole chain of answers; 10 of 10 leaning walls refused.
- The new sentence is plain and ASCII, and says what to do. No file of another crew was touched, nor
  `CHANGELOG.md`.

Could not confirm:
- That the Rust gives the same rooms the same answers: the copy's draws for the two-view rule and its
  flat-wall fit differ.
- `FacesUnchecked` is also the answer when two faces do not fit (a guessed focal length turns them too
  far). The enum's text says the answer fits, and the advice to add a board would then lead to
  `FacesOnly`, not to depth. Small; decide it with the words of `FacesOnly`.

What the lane should watch:
- `cargo clippy -p lumap-vision --all-targets -- -D warnings`
- `cargo nextest run -p lumap-vision calib::trust`. First to look at if red:
  `depth_that_is_called_known_is_right_up_to_one_scale` (all 7 seeds must be known, none may be missed),
  then `of_100_random_rooms_at_most_2_percent_called_known_have_a_face_over_3_degrees_off`, also for its time.
  `well_apart == 14` and `looked_at == 7` depend only on the drawing: if they fail, the drawing changed.
  Do not loosen a bound to pass: print `trust.tested` for the seed first.
- `cargo nextest run -p lumap-vision lens homography`

Verdict: ready for the lane, with doubts (two walls seen as four faces, wrong alike on one wall, are still answered `Full`; settle to-do point 6 before anything reads `Full`)

## Third pass: halves of one wall

2026-12-22, not built or run. The remedy of the second reading is in: `others_off_deg` leaves out, with a
face, every face whose level ray is within `FACE_OFF_DEG` (3 degrees) of its own, solves, and puts them
back. **The rule now:** `Full` needs every face with level edges to agree with where faces of *another*
direction alone put infinity. If they cannot say it surely, the answer is `FacesUnchecked`, or
`DepthUnsureTilt` where last time's infinity is given and passes its tests; both as before. No bound of
any test was changed.

Numbers from the Python copy (a copy, not the code), on the rooms the new tests draw: each wall seen as
two faces, parted 0.7 m from the corner.

| Rooms | Rooms | `Full` before | `Full` now | Now, the rest |
| --- | --- | --- | --- | --- |
| Both halves of a wall wrong alike by 5 to 25 degrees | 100 | 98 | 0 | 99 unchecked, 1 faces only |
| The same, with a board | 100 | 16 | 0 | 89 refused, 11 unchecked |
| Sound | 40 | 40 | 0 | 40 unchecked |
| Sound, with a board | 100 | 97 | 79 (none over 2.4 degrees off) | 18 unchecked, 3 refused |
| Of those, board and walls 15 degrees apart or more | 68 | 66 | 66 | 2 refused |

So a sound room with its walls in halves can still be `Full`, but only with a face of a third direction.
Four sound faces of two directions are `FacesUnchecked`, like a plain corner.

Rooms of the older tests whose answer changes in the copy: none of 133 (the 100 random rooms, the 12 with
a board along a wall, seeds 1000 to 1009, the 10 leaning walls, seed 4 with its whole chain of answers).
The flat walls, the parallel faces and the room with too few readings are answered before this check.

Halves that are both wrong but not alike (80 rooms with 2.5 to 3.5 degrees between them, 80 with 3.5 to 6):
none `Full`. A half just outside the 3 degrees is still asked, and is then itself over 3 degrees off.

New tests:
- `the_halves_of_one_wall_do_not_check_each_other`: 12 rooms wrong alike and 6 more with a board, none with
  depth. In the copy the old rule says `Full` for all of the 12.
- `walls_in_halves_are_known_only_with_a_face_of_a_third_direction`: 3 sound rooms without a board are
  `FacesUnchecked`; of 6 with one 15 degrees from both walls at most one may be missed (none is in the
  copy), and none may have a face over 3 degrees off.

Least sure of:
- Level edges wrong in two of three directions at once, in a way that agrees, are still `Full`: 2 of 80 rooms
  in the copy (17 and 23 degrees off), before and now. No test draws them.
- With a board, the smallest half has about 109 readings, and a face needs 60 good ones. If the Rust drops a
  face, `worst_face_deg` stops on its own count of the faces, not on a wrong answer. In the copy all five stay.
- A room with a faulty two-view rule is refused though sound (2 of 68); the Rust draws other samples.
- The two new tests judge 27 rooms and draw 8 more: some seconds, not measured.
- Whoever reads this next should not be its writer.

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
