# Square on the wall holds 3 % with a focal length 5 % off, also at 60 degrees

## Files changed

- `crates/lumap-vision/src/calib/directions.rs`: `refine_focal_from_levels` is now `refine_focal`.
  It also uses each face's `level` against the room's `up`, not only two walls, and weighs the
  answers in `f^2` by how much each can say.
- `crates/lumap-session/src/scan/surface/mod.rs`: `surface_wall_basis` (*Square to the object* and
  *Make level*) calls `polish_directions`, which until now nothing but a test called.
- `crates/lumap-vision/src/calib/directions_tests.rs`, `crates/lumap-session/src/scan/surface/tests.rs`: tests.
- `docs/rig/scan-details.md`, `docs/rig/scan.md`, `docs/adr/0001-straight-on-by-the-rooms-own-edges.md`.
  The pages under `site/` are not remade: `cargo xtask docs`.

## Tests written

- `synthetic_1m_square_on_walls_0_to_60_deg_within_1pct_exact_and_3pct_with_5pct_focal_error`
  (tightened: 3 % for the aspect and the diagonals at 0, 0.5, 15, 30, 45 and 60 degrees; was 4.2 %
  at 60 and no diagonals): `cargo nextest run -p lumap-vision synthetic_1m_square`
- `one_wall_tells_a_tilted_camera_its_focal_and_leaves_a_level_one_its_guess`:
  `cargo nextest run -p lumap-vision one_wall_tells`
- `a_square_on_its_point_stays_square_on_a_turned_wall_when_the_focal_guess_is_out` (through
  `square_surface_on_wall`): `cargo nextest run -p lumap-session a_square_on_its_point`
- These must stay green: `cargo nextest run -p lumap-vision polish_directions_combines` and
  `cargo nextest run -p lumap-session square_and_level_surface_on_wall`

## To check by hand in the app

- Scan with a camera tilted a little, put a four-corner surface on a wall that turns away, press
  *Fit to scan*, *Square to the object*: it squares as before, and no worse than before.

## To check on the real rig

- `tryout/straight-on-square-on-the-slanted-wall.md`, once with the camera level and once tilted
  about 10 degrees.

## Least sure of

- Nothing was compiled and no Rust test was run. The numbers come from a Python port, written from
  the source and kept outside the repository, of the line finder, `find_room_up`,
  `find_face_level`, `polish_directions` and `measure_quad`, on the same drawn pictures:

  | Case | Before | After | Test allows |
  |---|---|---|---|
  | aspect, 60 degrees, guess 5 % low / high | -3.7 % / +3.8 % | -2.3 % / +2.0 % | 3 % |
  | diagonals, worst of all turns, 5 % off | 0.6 % | 0.3 % | 3 % |
  | focal / true, one wall, level camera, guess 0.95 | 0.950 | 0.950 | within 0.001 of 0.95 |
  | focal / true, one wall, camera 10 degrees down, guess 0.95 | 0.950 | 0.987 | within 0.02 of 1 |
  | session: diagonals | 6.6 % | 2.2 % | 3 % |
  | session: worst corner | 3.7 degrees | 1.3 degrees | 2 degrees |
  | two walls, true focal 820 | not computed | 817 | within 59 |

  The port treats the session surface's corners as read exactly; the real test goes through
  `ProjectorMap` and RANSAC.
- The diagonals already held 3 % before this change; only the aspect at 60 degrees was over.
- In a real room the gain rests on the wall's edges being level to about 1 degree (the prior that
  was already in the code). An edge 1 degree out of level moves the focal by about 8 % with the
  camera 4 degrees down and a wall turned 60 degrees.
- `(&seen_cam, width)` relies on `&[Vec2; 4]` becoming `&[Vec2]` inside a tuple in an array.

## Left on the to-do

- The limit that maths sets: with an exactly level camera one wall cannot tell the focal length,
  and a guess 5 % off still costs 3.8 % at 60 degrees. The first guess can be 15 % off, which one
  slightly tilted wall brings from about 11 % to 7 % at 60 degrees. Two scans fix that:
  `the-phones-focal-length`.
- Surfaces made from an outline (`crates/lumap-session/src/outline_surface/shape.rs`) still use the
  guess unpolished.
- No "about" is shown on the surface: saving that mark would change the show file's format.
- The rig card, run by the owner.

## Changelog line

Squares stay square on walls that turn away: lumap corrects its guess of the camera's lens from the wall's own edges when the camera is tilted a little.

## Second reading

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
