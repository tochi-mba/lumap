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
