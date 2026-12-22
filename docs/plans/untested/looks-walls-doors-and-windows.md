# Window light 1.8 times larger

Written, not built or run. The numbers below come from a throwaway copy of the drawing maths in C,
not from lumap.

**The dragged hour is NOT proved safe.** Held at any one hour the look keeps the flash rule; an hour
changed many times a second can still brighten a place more than three times in that second. A look
cannot cure that; the to-do that does is `window-light-hour-eased`, with
`looks-are-told-an-eased-dial-and-hour` and `held-hour-changes-are-never-a-flash`.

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
- `the_drags_of_the_hour_tried_here_brighten_no_place_more_than_three_times` (a sample of 36 drags)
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

- **The dragged hour is not proved safe.** The passing test uses 36 drags where the count is three;
  wider counts reach four, and an hour sent to and fro six (numbers under Second reading).
- "1.8 times larger" was read as 1.8 times across and 1.8 times down. If the audit meant area,
  `LARGER` is 1.34.
- The counting tests draw about 17,000 small pictures; in a debug build they may take some seconds.
- That the slower leaves and the fainter car still look right was judged from numbers, not seen.

## Left on the to-do

- Everything about Breathing bricks, Night windows and Tetris: they are drawn in
  `generator/looks.rs`, which this change was not allowed to touch. Each has its own to-do now.
- `generator/mod.rs`, held by another crew: `GeneratorSource` should draw an eased hour. In `frame`,
  the hour drawn for `GeneratorKind::WindowLight` should follow the set one; how, and how slowly, is
  in `window-light-hour-eased`.

## Lines the lane must add

- `CHANGELOG.md`: "*Window light* is 1.8 times larger where the surface has the room, and old shows
  show the larger one. Its leaves stir more gently and the bass lets a little more light through them
  instead of shaking them, so at any one hour it does not flash at any speed; a passing car is
  fainter." (Not "never flashes": see the dragged hour.)
- `docs/design/library.md`, near line 38: "with *Move with the music* the branches sway with the
  bass" becomes "with *Move with the music* the bass lets a little more light through the leaves".
- `tryout/window-light-reads-as-real-light.md`, "What good looks like": "at 3 they toss; with music
  the branches sway with the bass" becomes "at 3 they stir plainly; with music a little more light
  comes through the leaves on the bass".
- The same sheet, "Edge cases to poke": "A very wide or very tall surface: the patch still fits
  inside with a margin and keeps its slant." becomes "A very wide or very tall surface: the patch
  still fits inside with a margin. On a tall one a low sun's patch stands up straighter." Nothing
  else in the sheet needs changing: its status is `untested` and `last_tested` is empty. Run
  `python scripts/tryout.py check` after, and `cargo xtask docs` for the library page.
- No name, label, blurb or dial changed.

## Claims in the to-do that were false

- Its header named `architectural.rs`, `door.rs` and `window.rs`; Bricks, Windows and Blocks are in
  `generator/looks.rs` (its own review block says so).
- "'Rain' draws a fixed grid": "Rain on glass" (`GeneratorKind::Water`, `nature.rs`) belongs to
  `looks-fire-water-and-sky`.
- `door.rs` is not involved: Somebody's in there is measured from its door's own shape and has no
  grid.

## Second reading

Read, not built or run, by someone who did not write it. Numbers are from a second copy of the
drawing maths in C, written from the Rust and not from the writer's copy.

**Verdict: ready for the proving lane**, with the dragged hour known and open. The change makes the
look safer than the one it replaces in every count; it does not make the dragged hour safe.

**1. Flash, at a held hour: holds.** Shapes 1:2, 1:1 and 16:9; hours 6, 7, 13, 17, 18, 18.2 and 23;
speeds 1, 4, 10 and -10; no bass, bass jumping on every picture, bass jumping every eight. The most
rises of a tenth in any second: 2 for a pixel, 1 for a place of `flash_tests.rs` (an eighth of the
picture each way). The old drawing gave 4 at midday and at least 8 with the bass. At speed 10 the
leaves drift about a quarter of the short side a second, under one leaf's width.

**Flash, when the hour is changed: does not hold.** In the copy:

| The hour | Most rises in a second at one pixel |
|---|---|
| The test's 36 drags | 3 |
| 450 whole-day drags forward from any hour, speed 10 | 4, in 7 of them (9 of 120,978 lit places) |
| The same backward | 4, in 9 |
| The same at speed 1 | 4, in 12, so a slow look does not avoid it |
| 7 and 17 in turn, every 0.1 s | 6, over 14 % of the picture |
| 10 and 14 in turn, every 0.1 s | 5, over 8 % |

No small cure exists in `window.rs`. One step of a 20-step day can lift a place by 0.9 of full light.
To keep each step under a tenth, the step from dark to lit would have to be spread over nine or more
steps, eleven hours of the day: no patch that moves, and no dusk. So nothing was drawn differently.
Also found: a glide alone does not cure an hour sent to and fro. `window-light-hour-eased` says what
did in the copy, and is kept because the two general to-dos do not say it.

**2. White: holds.** The brightest byte is 255, but only in red at midday, where blue stays under
235; the most light any pixel gives is 0.91. The largest share of a picture lit at all is 0.41.

**3. Easing: holds.** Nothing loops. Minute by minute the patch's size, place and slant move without a
step at 16:9, 4:1, 1:1, 1:2 and 1:4: where the full size gives way to the shrunk one, both rules give
the same patch. Nothing is cut at any of 5,760 hours of the day. A car is at nothing at both ends;
its two patches are two small swells at a place, each under a tenth. The two closest cars of 10,000
(0.32 s apart) gave 1 rise.

**4. Tests over every look:** read; the writer's list stands. At 32 by 32, 86 bytes differ between
1.25 s and 2.3 s, so the determinism test has room.

**The tests that changed.**

- `patch()`: only its moments moved. Its one user keeps every assert, and each holds in the copy:
  middles 20.7, -7.2, -18.6; leans 30.1, -2.6, -28.3; rows 155, 119, 157; the colours inside bounds.
- `the_leaves_stir_...`: "the same clock" and "the leaves stir" (4.0 s against 4.5 s) are unchanged,
  so the wind is still guarded (1,477 bytes differ). "The branches sway with the bass" (`!=`) is now
  more light in all, which is stricter than `!=` but passed by shadows that also move. Added: no
  byte is darker on the bass, and none lighter by more than 17. "The same again" is unchanged.
- `now_and_then_a_car_passes_in_the_night` is unchanged and needs 1.5 times the light; the fainter
  car gives 2.8.

**Size.** 1.8 is the side. The to-do says "1.8 times larger" and "1.8 times its old size", of a patch
whose size is written as a width and a length. A door and a square get 1.35 at sunrise and sunset.

**True as said:** the leaf shadows are placed by the wall and the clock alone, so a dragged hour does
not move them.

**Fixed here:** the module's comment and the change-log line no longer claim that nothing flashes;
the drag test is named and commented as the sample it is (its assert is untouched); the bass assert
above; a missing try-out line; `window-light-hour-eased` has the counts and names the two general
to-dos; `looks-bricks-laid-to-fit` says where that work now belongs.

**What a build is most likely to reject:** nothing seen. If the drag test counts 4 on another
machine's maths, that is the known fault: do the to-do, do not loosen the test.
