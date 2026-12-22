# Frost crystal grows with `TimedLayer`, Breathing bricks are embossed with `relief`

Written 2026-12-22, not built or run. The pictures and the counts of rises below come from a
throwaway Python copy of the drawing, not from the Rust code.

## Files changed

- `crates/lumap-sources/src/generator/seasonal/frost.rs` (new): the Frost crystal, taken out of
  `seasonal.rs`. The full crystal is worked out once a size, with how far it must have grown for
  each pixel to freeze; a frame compares that with how far it has grown. It used to be scaled up
  and down whole, so every line swept across the wall.
- `crates/lumap-sources/src/generator/architectural/bricks.rs` (new): Breathing bricks, taken out
  of `looks.rs`. The same 4 by 8 wall and mortar, with rounded, lit edges and a faint grain. The wave is a
  little slower (a breath in 6.3 s, it was 4.8 s, at speed 1): see the second reading.
- `generator/seasonal.rs`, `architectural.rs`, `looks.rs`: the old drawing out, one arm each in.
  Bricks now go through `architectural::render`, so they are given the music and answer it
  themselves in place of the pump in `render_live`. `generator/mod.rs` is not touched.
- `generator/helpers.rs`: the five dead-code allows are gone. `TimedLayer` lacked one thing: it
  kept a single size, so a look on a wall and on a door was worked out again for each on every
  frame. It now keeps the last six sizes (about 0.5 MB each).
- `generator/rises.rs` (new, tests only): counts how often one pixel rises by a tenth of full
  light in any second, and makes the hostile pulse.
- `generator/helpers_tests.rs`: lines added to `a_timed_layer_is_worked_out_once_a_size`.

What the copy counted, most rises of any one pixel in any second (limit 3):

| Look | Before, no music | Before, hostile music | After, either |
|---|---|---|---|
| Frost crystal, speed 10 / 3 / 1 | 12 / 5 / 2 | 11 / 11 / 12 | 2 / 1 / 1 |
| Breathing bricks, speed 10 / 3 / 1 | 3 / 1 / 1 | 13 / 18 / 20 | 2 / 1 / 1 (second reading) |

Light: the bricks' faces are as bright as before (at most 0.95); the shaded edges take 3 to 5
percent off the whole wall. The frost was pure white along its lines with a white tint and now
stops at 0.95; its lines are a fifth wider to make up for it. Full grown it gives 1.05 to 1.2
times the light it gave; over a whole round 0.91 times (256x256), because when it has melted back
it is a small star and not a tiny whole crystal. With music the bricks dip by 4.5 percent
between beats, not 30: that is what makes them safe.

## Tests written

- `cargo nextest run -p lumap-sources generator::seasonal::frost`
  - `what_has_frozen_stays_while_the_crystal_grows`
  - `it_never_goes_out_and_is_never_pure_white`
  - `the_whole_crystal_fits_a_door_a_square_and_a_wide_wall`
  - `no_place_brightens_more_than_twice_a_second_whatever_the_speed_and_the_music`
- `cargo nextest run -p lumap-sources generator::architectural::bricks`
  - `a_brick_stands_proud_and_is_lit_from_the_upper_left_on_any_shape`
  - `a_brick_is_never_pure_white_and_its_face_is_as_bright_as_ever`
  - `it_breathes_softly_with_the_music`
  - `no_place_brightens_more_than_twice_a_second_whatever_the_speed_and_the_music`
- `cargo nextest run -p lumap-sources generator::helpers`
  - `rises::the_count_sees_a_flash_and_not_a_ripple`
  - `tests::a_timed_layer_is_worked_out_once_a_size` (extended)
  - `tests::a_size_being_worked_out_holds_up_no_other` (second reading)

Existing tests that loop over the looks, by reading:

- `flash_tests.rs`: asks for a quarter of the picture; the counts above are for any pixel.
- `wall_tests.rs`, `the_facade_looks_leave_their_gaps_black`: mortar black at the corner and in
  rows 0 to 2 (the brick's cover is unchanged), 0.136 black (over 0.08), pixel (100, 16) about 200,
  brightest 243. `no_look_jumps_where_its_loop_comes_round`: both looks are smooth in time.
- `every_generator_is_deterministic_and_consistent`: pure functions of time; what is kept
  between frames depends on the size alone. Both change between 1.25 s and 2.3 s.
- `the_look_generators_render_and_the_first_batch_kinds_do_not`: the bricks are now drawn
  "elsewhere" and `looks::render` gives `None`, which is what it asks.
- `the_frost_crystal_is_six_fold` and `each_lights_its_shapes_on_black_...` (`seasonal.rs`): the
  crystal is folded as before, black over 0.75 of the picture; a beat still adds light.
- `silence_draws_every_look_as_it_always_has`, `told_nothing_every_look_draws_what_it_always_drew`:
  quiet music is a gain of exactly 1 and a swell of 0.
- `parity_all_content.rs`: both light far more than 20 pixels at 0 s.
- `no_generator_costs_many_times_what_the_others_do`: takes the best of five, and only the first
  works out the layer.

## To check by hand in the app

- GOLDEN THAT CHANGES: `looks` (`tests/golden/looks.main.png`), only the top right cell
  (`bricks`). The branch of `looks-drawn-ones-rebuilt` (the hearts) changes another cell of the
  same picture: merge both, then regenerate once, this one file only (`UPDATE_GOLDENS=1` on the
  `looks` case; put back any other golden it touches), and look: bright upper and left edges, dark lower and right ones,
  black mortar in the same places; nothing else in the picture may differ. No golden has the frost.
- Picture in the README that goes stale: `docs/images/looks/bricks.png`
  (`cargo test -p lumap-sources -- --ignored render_look_previews`).
- No pinned pixel test changes.
- Library, Looks: Frost crystal at speed 1 for 20 s: branches grow out of the arms, nothing slides
  or swells, and it melts back to a small star with a hexagon.
- Breathing bricks on a wide wall, a square and a door: the rounded edge is equally wide all round.
- `cargo test -p lumap-sources --release -- --ignored --nocapture generator_costs`, before and after.

## To check on the real rig

- Bricks from 3 m: do they look laid? Is the relief still seen when the wave is at its darkest?
- Frost crystal on a window: is the slow glint pleasant, and is it bright enough?
- Bricks with "Move with the music" on: the answer to a beat is now slight. Is that enough?

## Least sure of

- Nothing was compiled. Lines to watch: the two `const _: () = assert!(..)` in `frost.rs`;
  `mod bricks;` inside `architectural.rs` and `mod frost;` inside `seasonal.rs` (they resolve to
  `architectural/bricks.rs` and `seasonal/frost.rs`); `pub(in crate::generator)` in `rises.rs`.
- `bricks.rs` uses `Timed` as a kept picture (every pixel lit from 0), not as something that grows.
- 0.95 of the tint is taken as "not pure white".

## Left on the to-do

- Nothing of its own wish. The lane closes it once this is built and looked at.
- `looks-walls-doors-and-windows` also asks for relief in the bricks: that part is written here.
  Counting the bricks from the surface's shape is still its own, and is now `cell` and `inside`
  in `architectural/bricks.rs`.
- New to-do `looks-pump-is-a-flash-on-wild-music`: the 30 percent dip in `render_live` is a flash
  for every look with no answer of its own. It is in `generator/mod.rs` and `pulse.rs`.

## Lines the lane must add

- `CHANGELOG.md`: "Breathing bricks now have rounded, lit edges, and Frost crystal grows along its
  own branches; both keep under three brightenings a second at any speed and with any music. Old
  shows show the new ones."
- `docs/reference/whats-new/0-16.md`: the same, and that the bricks breathe a little slower.
- No name, label or blurb changes.

## Second reading

Read 2026-12-22 by somebody who did not write it. Not built, not run. The counts come from a
throwaway C copy of both looks, with the measure of `flash_tests.rs`.

Changed on this branch:

- `architectural/bricks.rs`: the wave goes at 1.0 radian a second at speed 1 (`BREATH`), it was
  1.3, and its test now asks for at most two rises. At 1.3, and at every pace down to 1.1, some
  brick rose three times in the first second at speed 10 or -10; at 1.05 it still did for some
  starts under hostile music; at 1.0 none did in 16 starts. The owner may notice the slower breath.
- `seasonal/frost.rs`: its test asks for at most two rises, which is what it counts.
- `helpers.rs`, `TimedLayer::get`: a layer is worked out with the lock open. It was held, so the
  projector's thread could wait behind a preview's first frame: 4 to 7 ms for the bricks, 13 to
  16 ms for the frost in the copy (one core of a busy machine), a whole frame at 60 a second. Two
  threads new to one size may now both work it out; the first is kept. New test
  `a_size_being_worked_out_holds_up_no_other`: with the lock held it fails after 20 s.
- The to-do `looks-pump-is-a-flash-on-wild-music` names its double on another branch.

Read as a compiler: both `const` asserts are plain f64 sums and comparisons, as the one already in
`architectural.rs`; the two `mod` lines resolve to their folders; `rises.rs` is declared in
`helpers.rs` under `#[cfg(test)]` with a `#[path]`, so `generator/mod.rs` needs no line. With the
allows gone every item has a user outside the tests: `relief` (bricks), `Timed::new`,
`Timed::lit`, `TimedLayer::new`, `TimedLayer::get` (both looks), `SIZES` (`get`).

`TimedLayer`: at most six layers a look, two `f32` a pixel, about 65,000 pixels whatever the
shape: 0.5 MB each, 3 MB a look. The one made first goes first, used or not. No unwrap: a poisoned
lock is taken as it is. No look on `crew5/base` used it. Written in the steam calls `new` and
`get`, whose signatures are unchanged.

Dispatch: `moving` asks `architectural` first, which now claims the bricks; nothing else does. So
`render_live` returns before its 30 percent dip and `render_sized` never reaches `looks::render`
for them. The bricks dip by `softened().pump()`, 4.5 percent. Frost is claimed by `seasonal` as
before and never had the dip.

- FLASH: most rises in any second, 1:2, 1:1, 16:9 and the test's small square, music quiet or
  hostile. Bricks: 2 at speed 10 and -10, 1 at 1, 3 and 4, for a pixel and for an 8 by 8 place.
  Frost: a pixel 2 at speed 10 and -10, a place 1; 1 at speeds 1, 3 and 4 (these three counted
  on the small square only).
- WHITE: both stop at 0.95 of the tint before the dither: 243 of 255 at most. Asserted for both.
- EASING: the frost grows and melts over 0.03 of its reach and never goes out; the bricks only
  breathe. Neither has a seam: both are sines of the time.
- LOOPS: the tests over every look were read against both; the black, brightness and size figures
  were counted again (bricks 0.136 black, pixel (100, 16) 174; frost 0.74 black or more).

Tests: `rises.rs` counts as `flash_tests.rs` does but for four things. Every pixel is a place, not
an average of 16 points; 60 pictures a second, not 30; it counts the rises alone, not half of all
turns; and it has no rule that the darker side is under four fifths. All four make it stricter.
Its tests ask for at least one rise too, so a black picture fails them.

Most likely to be refused by a build: nothing known. Risks left:

- The unmerged branch of the look Eyes in the dark also mends the OLD `frost` in `seasonal.rs`
  and adds a test there: a merge conflicts. Keep this branch's `seasonal/frost.rs` and drop that
  mend; its test should pass on the new crystal, to be run.
- More than six shapes of one look at once, or dragging a corner (a new size at each step), works
  a layer out again and again: up to a frame's time each. Not seen on a normal show.
- This branch changes, in `looks.rs`, only the `Bricks` arm of `render`; in `architectural.rs`,
  the top comment, `mod bricks;` and one arm of `render`.

Verdict: one more reading of `TimedLayer::get` and its new test, then ready for the proving lane.
