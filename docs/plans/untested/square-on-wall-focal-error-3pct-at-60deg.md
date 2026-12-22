# Square on the wall holds 3 % with a focal length 5 % off, also at 60 degrees

## Files changed

- `crates/lumap-vision/src/calib/directions.rs`: with one face found, `polish_directions` moves the
  focal by at most what changes a shape by 0.95 % (`nudge_focal_from_one_wall`,
  `ONE_WALL_SHAPE_CHANGE`) and carries the directions it had through the new focal. With several faces
  it does what it did before this to-do: `refine_focal_from_levels` is back word for word.
- `crates/lumap-session/src/scan/surface/mod.rs`: `surface_wall_basis` (*Square to the object* and
  *Make level*) calls `polish_directions`, which until now nothing but a test called.
- `crates/lumap-vision/src/calib/directions_tests.rs`, `crates/lumap-session/src/scan/surface/tests.rs`: tests.
- `docs/rig/scan-details.md`, `docs/rig/scan.md`, `docs/adr/0001-straight-on-by-the-rooms-own-edges.md`.
  The pages under `site/` are not remade: `cargo xtask docs`.

## Tests written

- `crooked_edges_on_one_wall_cost_a_right_focal_guess_no_more_than_1pct` (new; walls at 0 to 60
  degrees, camera 2 to 10 down, edges 1 and 2 degrees out both ways, and edges that disagree):
  `cargo nextest run -p lumap-vision crooked_edges_on_one_wall`
- `synthetic_1m_square_on_walls_0_to_60_deg_within_1pct_exact_and_3pct_with_5pct_focal_error`
  (3 % for the aspect and the diagonals at every turn once polished, and the old limits with the
  guess kept): `cargo nextest run -p lumap-vision synthetic_1m_square`
- `one_wall_moves_a_tilted_cameras_focal_a_little_and_leaves_a_level_one_its_guess` (was
  `one_wall_tells_...`): `cargo nextest run -p lumap-vision one_wall_moves`
- `a_square_on_its_point_is_squarer_on_a_turned_wall_when_the_focal_guess_is_out` (was
  `..._stays_square_...`; through `square_surface_on_wall`):
  `cargo nextest run -p lumap-session a_square_on_its_point`
- These must stay green: `cargo nextest run -p lumap-vision polish_directions_combines` and
  `cargo nextest run -p lumap-session square_and_level_surface_on_wall`

## To check by hand in the app

- Scan with a camera tilted a little, put a four-corner surface on a wall that turns away, press
  *Fit to scan*, *Square to the object*: it squares as before, within 1 %.

## To check on the real rig

- `tryout/straight-on-square-on-the-slanted-wall.md`, once with the camera level and once tilted
  about 10 degrees.

## Least sure of

- Nothing was compiled and no Rust test was run. The numbers come from a Python port, written from
  the source and kept outside the repository, of the line finder, `find_room_up`,
  `find_face_level`, `polish_directions` and `measure_quad`. See the tables in the rework below.
- The rendered test at 60 degrees comes out 2.8 % (2.9 % with the wall moved 1 cm), limit 3 %.
- The cap holds for a flat surface to first order; the worst found was 0.954 % against 1 %.
- How far out of level real edges are, and how often a guess is within 5 %, is not measured. The
  correction pays only where the edges are level to about half a degree.
- The port treats the session surface's corners as read exactly; the real test goes through
  `ProjectorMap` and RANSAC.

## Left on the to-do

- 3 % at 60 degrees holds with a guess 5 % off only when the wall's edges are level and the camera is
  tilted about 4 degrees or more. It does not hold with a level camera (3.8 %), a camera tilted 2
  degrees (3.4 %), or edges out of level the wrong way (up to 4.8 %). A guess 15 % off goes only from
  about 11 % to 10 %. One wall cannot do better safely; `the-phones-focal-length` can.
- Surfaces made from an outline (`crates/lumap-session/src/outline_surface/shape.rs`) still use the
  guess unpolished.
- No "about" is shown on the surface: saving that mark would change the show file's format.
- The rig card, run by the owner.

## Changelog line

Squares come out a little squarer on walls that turn away: lumap nudges its guess of the camera's lens from the wall's own edges when the camera is tilted, by no more than 1 % of the shape, so a crooked edge cannot spoil a good guess.

## Second reading

Of the version before the rework: its numbers, names and verdict are about that code.

Read, not built. No cargo was run.

Checked:

- The rename: `refine_focal_from_levels` is private, had one caller (`polish_directions`), and the
  old name is left only in this file.
- `&[(&seen_cam, width)]`: the parameter's type `&[(&[Vec2], f64)]` reaches into the array and the
  tuple, so `&[Vec2; 4]` becomes `&[Vec2]` there. A ten-line program of the same shape, outside the
  repository, compiles and runs with `rustc`; so does the
  `once(&up).chain(&found[i + 1..])` loop. The older two-wall test already leans on the same rule.
  Nothing to fix.
- Nothing moves by itself. `square_surface_on_wall` and `level_surface_on_wall` are reached only from
  *Square to the object*, *Make level*, *Fit all to scan* and the lab's square action. Each still
  makes one `edit`, so one undo step, and that code is not touched. A surface squared before keeps
  its corners; pressing again can now move them a little.
- `outline_surface/`, `features/shapes.rs` and `find/mod.rs` are not touched. The two do disagree
  about the focal length: `Ruler::of` (surfaces made from an outline) keeps the guess, squaring now
  polishes it. So *Square to the object* on a surface just made from an outline can change its
  proportions, by the size of the correction: with a guess 15 % out, a wall turned 60 degrees and a
  camera 4 degrees down, about 3 to 4 %.
- The numbers: the writer's port was read against the source and run again, with the wall moved 1
  to 3 cm and the session wall turned 49.8 to 50.6 degrees, to see how near the limits are.
  At 60 degrees the aspect is 2.0 to 2.3 % out (limit 3 %); session diagonals 1.2 to 2.4 % (limit
  3 %; 5.4 to 6.6 % before, so the test fails without the change), worst corner 0.8 to 1.4 degrees
  (limit 2); one wall 0.950 level and 0.987 tilted. The two walls' 817, worked by hand: holds.

Fixed:

- The tightened test no longer measured with the guess kept, which a level camera and every outline
  surface still do. That assertion (3 %, 4.2 % at 60 degrees) is back beside the new 3 %, so the test
  only got stricter, and its comment says the 3 % takes the camera's 4 degrees of tilt.
- `docs/rig/scan-details.md` said more tilt is always better, and not that the edges must be level.

Doubts, worked out with the port on exact lines, not measured in a room:

- When the guess was already right, crooked edges now make it worse. A wall turned 60 degrees, camera
  4 degrees down, every edge on the face 1 degree out of level: aspect 0 % before, 3.7 % after; 2
  degrees out: 7.2 %. With a guess 15 % out it is mostly better than before (level edges: 11 % to 7 %).
  So "no worse than before" above does not hold for a face whose only edges are a crooked picture's.
- When `find_face_level` has only one line, or its free fit is refused, `level` is forced square to
  `up` under the guess, and `refine_focal` reads that as evidence for the guess. With one wall this
  only keeps the guess, as before. With several faces it would dilute the two-wall answer; no
  shipped caller passes several.
- Two surfaces on one wall are polished each from its own edges, so may get slightly different focal
  lengths.

For the lane to watch: the 2.2 % session diagonals (the port reads the corners exactly, the test goes
through `ProjectorMap`); `clippy::too_many_lines` on the new session test (94 lines of 100 by count);
`cargo xtask docs` for the two pages.

Verdict: ready for the lane, with doubts (crooked edges can make a good guess worse)

## Rework after the second reading

Written, not built. The lead held the change: with a guess that was already right, edges 1 degree out
of level took the shape from 0 % to 3.7 % wrong.

**Why a cap.** A wall whose edges are all 1 degree out looks exactly like a wall with level edges and a
wrong focal length: the edges agree with each other perfectly in both. So asking the edges to agree
does not catch it, and a tighter prior that meets the 1 % leaves almost nothing of the gain with the
camera 4 degrees down. A cap keeps the most. It is set on the shape, not on the focal length: a focal
length `x` longer stretches the room by `x` along the view, which changes a plane's proportions by at
most `x * (1 - n_z^2)`, for any shape anywhere in the picture.

**No second search.** The first version found the lines' directions again under the new focal length.
With edges that disagree this could settle on other lines and jump: one drawn wall went from 0.2 % to
7 % wrong even with the cap. The directions now keep their vanishing points, so the cap is the
whole change.

Worst of a square's and a diamond's aspect and diagonals, in %, from the port on exact lines, edges
out in the direction that hurts most: guess kept / first version / now.

| Guess | Wall | Camera down | Edges level | 0.3 deg out | 1 deg out | 2 deg out |
|---|---|---|---|---|---|---|
| right | 30 | 4 | 0 / 0 / 0 | 0 / 0.4 / 0.4 | 0 / 1.2 / 0.9 | 0 / 2.3 / 0.9 |
| right | 45 | 4 | 0 / 0 / 0 | 0 / 0.8 / 0.8 | 0 / 2.9 / 0.9 | 0 / 6.0 / 0.9 |
| right | 60 | 2 | 0 / 0 / 0 | 0 / 0.8 / 0.8 | 0 / 2.7 / 1.0 | 0 / 5.6 / 1.0 |
| right | 60 | 4 | 0 / 0 / 0 | 0 / 1.1 / 0.9 | 0 / 4.0 / 0.9 | 0 / 8.5 / 0.9 |
| right | 60 | 10 | 0 / 0 / 0 | 0 / 1.0 / 0.9 | 0 / 3.3 / 0.9 | 0 / 7.0 / 0.9 |
| 5 % low | 45 | 4 | 2.5 / 1.8 / 1.8 | 2.5 / 2.6 / 2.6 | 2.5 / 4.5 / 3.5 | 2.5 / 7.5 / 3.5 |
| 5 % low | 60 | 2 | 3.9 / 3.4 / 3.4 | 3.9 / 4.2 / 4.2 | 3.9 / 6.2 / 4.8 | 3.9 / 9.2 / 4.8 |
| 5 % low | 60 | 4 | 3.8 / 2.5 / 2.9 | 3.8 / 3.7 / 3.7 | 3.8 / 6.6 / 4.8 | 3.8 / 11.2 / 4.8 |
| 5 % low | 60 | 10 | 3.6 / 0.9 / 2.7 | 3.6 / 0.1 / 2.7 | 3.6 / 4.2 / 4.2 | 3.6 / 7.9 / 4.5 |

A right guess: over walls at 0 to 60 degrees, camera 2 to 10 down (and 4 and 10 up), edges up to 2
degrees out both ways, the worst added error is 0.954 % (first version: 8.8 %).

How much of the gain is kept, guess 5 % off and level edges: at 45 degrees all of it with the camera
4 down; at 60 degrees about three quarters with the camera 4 down (3.8 to 2.9, was 2.5) and a third
at 10 down (3.6 to 2.7, was 0.9). Edges 0.3 degree out the wrong way, at 60 degrees and 2 down, make
it 0.35 % worse.

500 random walls each, 30 to 60 degrees, camera 2 to 10 degrees up or down, guess out by 5 % (one
sigma), all of a wall's edges out together by the first column (one sigma). Mean aspect error, in %:

| Edges out by | Guess kept | First version | Now | Share of walls made worse now |
|---|---|---|---|---|
| 0.1 deg | 2.03 | 1.13 | 1.50 | 10 % |
| 0.3 deg | 2.03 | 1.30 | 1.64 | 25 % |
| 0.5 deg | 2.03 | 1.55 | 1.76 | 33 % |
| 1 deg | 2.00 | 2.31 | 1.91 | 46 % |

So in a crooked room the correction does almost nothing on average, and never costs more than 1 %.
1479 more walls whose edges and uprights each lean on their own: 3.20 kept, 3.15 now. There the 1 %
is of the shape as it was: a wall already read 30 % wrong went to 31 %.

Two tests from the first version of this change claimed what the cap gives up, and are rewritten, not
kept: the focal within 2 % of the truth at 10 degrees of tilt (now 0.962 of it from 0.95), and
diagonals within 3 % with a guess 10 % off (now a guess 5 % off: 2.9 % kept, 2.0 % now, and the test
asks for at least 0.5 % better than the guess kept). No test from before this to-do changed.
