# tags-while-you-carry-the-camera, part 1: the tag picture and its reader

Written 2026-12-22, not built or run. Nothing in the app calls it yet: a person notices nothing.

## Files changed

- `crates/lumap-vision/src/tags/mod.rs` (new): `TagGrid`, `Tag`, `DOT`, `LARGE_DOT`, the patterns.
- `crates/lumap-vision/src/tags/draw.rs` (new): `TagGrid::draw`.
- `crates/lumap-vision/src/tags/read.rs` (new): `TagGrid::read`.
- `crates/lumap-vision/src/tags/tests.rs` (new).
- `crates/lumap-vision/src/lib.rs`: `pub mod tags;`.
- `todo/tags-while-you-carry-the-camera.md`: what is left, and what part 1 settled.

## Tests written

All with `cargo nextest run -p lumap-vision tags::tests`:

- `the_picture_has_the_tags_the_plan_says_and_half_of_it_is_lit`
- `no_two_tags_look_alike_however_they_are_turned`
- `a_photo_at_a_slant_gives_every_corner_to_a_fraction_of_a_pixel`
- `blur_and_a_squeezed_video_picture_are_read_too`
- `a_camera_on_its_side_or_upside_down_reads_the_same_tags`
- `a_small_picture_reads_the_large_tags_where_it_cannot_read_the_small_ones`
- `tags_beside_the_edge_of_a_box_are_read_right_and_none_bent_over_it_is_far_out`
- `a_picture_without_these_tags_gives_none`
- `a_tag_seen_twice_is_left_out`

The limits in them come from a throwaway Python sketch of the same method on the same drawn walls
(not in the repository, and not this code): 190 of 190 tags on the slanted wall, corners 0.08 to
0.13 px out in the middle and 0.34 at worst, 0.55 for the large tags in the small picture. A
result far from those is a mistake in the Rust, not in the limits.

## To check by hand in the app

Nothing: no screen reaches it.

## To check on the real rig

Not yet possible from the app. Once part 2 shows the picture: how many tags a phone reads across
the room at each size, and whether focus, glare or the projector's pixel grid costs any.

## Least sure of

- Nothing compiled it. Read with most care by the reviewer: the closures in `read.rs` (`by_light`,
  `line`) and the generic `misses` in the tests.
- The sketch differs from the Rust in small ways: it blurs before rounding to whole levels, its
  noise is a true bell curve, and its simplified hull has at most ten corners or is given up.
- How long `read` takes on a 1280x720 or 1920x1080 picture. It is one pass over the pixels, a
  labelling and a few hundred line fits; it is meant for a worker at four pictures a second.
- A projector sharper than Full HD: a 100 px tag is then small on the wall. `TagGrid::new` takes
  any dot, but only 10 and 16 were tried.
- Real blur from a moving hand was not drawn, only round blur; a smeared tag should fail to read.

## Left on the to-do

- Part 2: choosing views, the words, the ring and the automatic start. Left on purpose: it lights
  the wall while a person walks past the lens, at the level `scan/dimming.rs` holds, so it is one of
  the kinds that are never written first. `scan/session.rs` and `session_tick.rs` are untouched.
- Part 3: `stereo_pose` widened from two views to many, and the scan using it.
- Its documents (`docs/rig/scan.md`, `docs/rig/phone-camera.md`, what's new, a try-out card) belong
  with part 2, when there is something to see.

## Changelog line

None for a person yet. If the lane wants one: "The picture of tags a camera will learn the room
from, and the reader for it, are in the vision crate; nothing shows it yet."
