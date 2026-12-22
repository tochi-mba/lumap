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

- `of_200_random_rooms_at_most_2_percent_called_known_have_a_face_over_3_degrees_off` (half the
  rooms have a leaning wall, wrong level edges or a guessed focal length)
- `depth_that_is_called_known_is_right_up_to_one_scale`
- `one_flat_wall_is_never_called_known_whatever_rule_and_edges_come_with_it` (200 walls)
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
- How long the two tests of 200 rooms take: each room fits the two-view rule (400 draws) and the
  flat wall. Guessed at under a minute each at the test profile's level 2. If they are too slow,
  a camera picture of 240 by 135 is the first thing to try.
- `off_one_plane` uses the lens the flat-wall fit finds, not the scan's own.
- The test rooms draw no shadows, no lens bend and no coarse bands.
- `depth_that_is_called_known_...` allows 6 %; the copy's worst was 3 % over 150 rooms.
- Two faces with wrong level edges on one of them are not caught (see the module's text).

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
