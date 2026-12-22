# Window light 1.8 times larger

Written, not built or run. The numbers below come from a throwaway copy of the drawing maths in C,
not from lumap.

This is a **dangerous kind**: light in a room with people. It wants a reader who did not write it.

What changed for a person: the slanted patch of window light is 1.8 times as wide and as long, bars
included, where the surface has the room. On a door or a square a low sun's patch first stands up
straighter (never under half its slant), then shrinks in proportion: 1.35 times its old size at
sunrise and sunset, the full 1.8 through the middle of the day.

**The look already broke the safety rule, so that was mended first.** The most times one place rose
by a tenth of full light in one second, old and new:

| At speed 10 | Old | New |
|---|---|---|
| Midday, no music | 4 | 2 |
| Midday, bass jumping on every picture | 25 | 2 |
| Night, cars passing | 2 | 1 |
| A day dragged in 20 steps in a second, no music | 5 | 3 |
| The same, bass jumping | 24 | 3; now and then 4 (see Least sure of) |

How: the leaves drift more slowly (about a third of the old rate) and are larger with the window;
the bass no longer moves the shadows, it thins them by 6 % of the light; the shadows are placed on
the wall, not in the patch, so a dragged hour does not move them too.

**One thing is dimmer:** a passing car's light peaks at 0.17 of the lamp's full drive, was 0.5. At
0.5 a car's two patches were two more rises in the second an hour is dragged. They now cover 3.2
times the area, so on a wide wall a passing car adds about as much light in all as before, and less
on a square. The sun and the street light are exactly as bright as they were.

## Files changed

- `crates/lumap-sources/src/generator/window.rs`
- `crates/lumap-sources/src/generator/window_tests.rs`
- `todo/looks-walls-doors-and-windows.md` (trimmed), and new:
  `todo/looks-bricks-laid-to-fit.md`, `todo/looks-night-windows-lived-in.md`,
  `todo/looks-falling-blocks-real-pieces.md`, `todo/window-light-hour-eased.md`

## Tests written

All: `cargo nextest run -p lumap-sources generator::window`

- `the_window_is_1_8_times_its_old_size_and_the_same_shape_on_any_surface` (16:9, 4:1, 1:1, 1:2)
- `at_every_hour_the_whole_window_fits_and_is_larger_than_it_was`
- `no_place_brightens_more_than_three_times_a_second_at_full_speed_whatever_the_music` (10 and -10)
- `the_hour_dragged_through_a_day_in_a_second_brightens_no_place_more_than_three_times`
- `nothing_the_window_lights_is_pure_white`

The copy, run over the same moments as the two counting tests, gave 1 and 3 for the new drawing and
16 to 24 for the old one by day, so both should fail without the change.

Changed in existing tests, line by line:

- `patch()` (used by `the_patch_leans_away_from_the_sun_...`): its moments are ten times further
  apart. It averages moments so the leaves even out, and slower leaves need longer. No bound moved.
- `the_leaves_stir_with_the_wind_and_sway_with_the_bass` is now `..._and_thin_with_the_bass`, and
  asks for more light on the bass, not only another picture.

Tests over every look, by reading:

- `flash_tests.rs`: it counts a quarter of the picture; no single place passes two a second.
- `wall_tests.rs`: Window light is only in `no_look_jumps_where_its_loop_comes_round`; nothing in it
  loops, and all of it moves more slowly than before.
- `parity_all_content.rs`: compares the software and the graphics card on the same picture.
- `every_generator_is_deterministic_and_consistent`: a pure function of its inputs; the leaves have
  moved between 1.25 s and 2.3 s. Closest call: at 32 by 32 some pixel must differ by one step.
- The cost test: up to 2.5 times as many lit pixels, one noise lookup each. Topo contours does two
  for every pixel of the picture.

No golden case and no picture in `docs/images` shows Window light (`grep window_light tests
crates/lumap-render docs/images` finds nothing).

## To check by hand in the app

- Window light on a wall, a square and a door at 7, 13, 18 and 23: larger, soft, never cut.
- At speed 1 the leaves still visibly stir. They are slower than they were on purpose.
- At night a passing car can still be seen.
- `generator_costs` in release, before and after.

## To check on the real rig

- `tryout/window-light-reads-as-real-light.md`, which needs its bass line changed (below).
- Drag *Time of day* end to end quickly at speed 10 and watch the middle of the patch.

## Least sure of

- **The dragged hour is not proved safe.** In wider counts (thousands of drags, three shapes) about
  one lit place in 100,000 rose a fourth time in the second of a whole-day drag at speed 10, never a
  fifth. The passing test uses 36 drags where the count is three. Reversed and shorter drags gave
  three at most. A look sees one instant and cannot ease a jump; the cure is in `generator/mod.rs`
  (`window-light-hour-eased`).
- "1.8 times larger" was read as 1.8 times across and 1.8 times down. If the audit meant area,
  `LARGER` is 1.34.
- The counting tests draw about 17,000 small pictures; in a debug build they may take some seconds.
- That the slower leaves and the fainter car still look right was judged from numbers, not seen.

## Left on the to-do

- Everything about Breathing bricks, Night windows and Tetris: they are drawn in
  `generator/looks.rs`, which this change was not allowed to touch. Each has its own to-do now.
- `generator/mod.rs`, held by another crew: `GeneratorSource` should draw an eased hour. In `frame`,
  the `dial` given to `helpers::Tuning` for `GeneratorKind::WindowLight` should follow the set one at
  no more than a day in about four seconds.

## Lines the lane must add

- `CHANGELOG.md`: "*Window light* is 1.8 times larger where the surface has the room, and old shows
  show the larger one. Its leaves stir more gently and the bass lets a little more light through them
  instead of shaking them, so nothing in it flashes at any speed; a passing car is fainter."
- `docs/design/library.md`, near line 38: "with *Move with the music* the branches sway with the
  bass" becomes "with *Move with the music* the bass lets a little more light through the leaves".
- `tryout/window-light-reads-as-real-light.md`, "What good looks like": "at 3 they toss; with music
  the branches sway with the bass" becomes "at 3 they stir plainly; with music a little more light
  comes through the leaves on the bass".
- No name, label, blurb or dial changed.

## Claims in the to-do that were false

- Its header named `architectural.rs`, `door.rs` and `window.rs`; Bricks, Windows and Blocks are in
  `generator/looks.rs` (its own review block says so).
- "'Rain' draws a fixed grid": "Rain on glass" (`GeneratorKind::Water`, `nature.rs`) belongs to
  `looks-fire-water-and-sky`.
- `door.rs` is not involved: Somebody's in there is measured from its door's own shape and has no
  grid.
