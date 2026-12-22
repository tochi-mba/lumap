# Candlelight with a wick and wax

Written 2026-12-22, not built or run. The to-do named five looks; this change does one of them,
Candlelight, and the other four are to-dos of their own (see "Left on the to-do").

The numbers below come from a throwaway copy of the maths in Python, not from this code.

## What was wrong and what it is now

- It was a flame hanging in the dark. It is now one wax candle: a flame on a dark wick, the melted
  pool, wax that glows from the flame down, two runs of wax, and the soft light around it. It is
  measured by the picture's short side, so it is the same candle on a door, a square and a shelf;
  on a tall surface the wax is longer.
- **The old candle was not safe.** In places a sixteenth of the picture wide it rose by a tenth of
  full light 6 times in a second at speed 10 with no music, and at any speed, with the music switch
  on and a hostile pulse, 15 times (the 30 % dip every look in `nature.rs` gets). The new one counts
  at most 3 in every single pixel at 32, 48, 64 and 128 pixels a side, at speed 10 and -10, from
  0 s and 300 s, with no music and with the pulse at its two ends on alternate frames.
- How: everything that moves the flame's outline is slower than it was (the sway takes 14 s at
  speed 1 since the second reading, the height 7 s), and only a shimmer of 1.3 % in brightness is quick. It is moved from
  `nature.rs` to `hearth.rs`, where a look is handed the pulse: the music breathes in the dim halo
  (down to 55 % between beats) and moves the flame by 2 %. The most any pixel changes from the
  pulse is 0.035 of full light.
- Not dimmer: its mean light is 8 % more than it was (white tint, over 40 s).
- Not white: the palest pixel with a white tint has 193 of 255 in blue. Before, the heat could reach
  1, which is pure white.

## Files changed

- `crates/lumap-sources/src/generator/hearth/candle.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/hearth/candle_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/hearth.rs`: `mod candle;`, one arm, the header.
- `crates/lumap-sources/src/generator/nature.rs`: the old candle, its `flicker` and its test are gone.
- `todo/`: this to-do cut to the candle, and five new ones.

`generator/mod.rs` needs nothing: the file is a module of `hearth.rs`, and `moving` asks `hearth` first.
The kind, its name, tint, blurb and saved form are as they were: no schema change.

## Tests written

All with `cargo nextest run -p lumap-sources generator::hearth::candle`:

- `a_candle_wavers_but_never_goes_out` (moved from `nature.rs`, new bounds)
- `the_flame_stands_on_a_dark_wick_and_narrows_to_its_tip` (takes over the taper asserts of the old test)
- `it_is_a_whole_candle_of_the_same_shape_on_any_surface` (1:2, 1:1 and 4:1)
- `nothing_of_it_is_pure_white`
- `the_music_breathes_in_the_halo_and_changes_no_point_by_half_a_flash`
- `a_rise_is_counted_when_it_is_a_tenth_and_only_then` (the counter itself)
- `at_speed_ten_with_the_wildest_music_no_point_rises_more_than_twice_a_second` (through `GeneratorSource`)

The tests that go over every look, by reading:

- `flash_tests.rs`: no rate in `flashing.rs`, so it is measured at speed 10; no single pixel passes 3,
  and the test asks it of a quarter of the picture.
- `wall_tests.rs`: `water_fire_and_sky_are_black_where_nothing_burns_or_shines` reads pixel (128, 160),
  which the copy gives as 255 red at 0 and 3 s, two thirds black, and an edge all black. No loop, so
  12 s and 20 s are ordinary moments. Unchanged.
- `generator/mod.rs`: a pure function of its inputs; 1.25 s and 2.3 s differ at 32 pixels; tint and
  alpha go through `Canvas::paint`; quiet is the plain picture (`pump` is 1). Cost: the same kind of
  arithmetic per pixel as before, with the wax and wick added; no loop but two runs of wax.
- `generator/looks.rs`: `the_look_generators_render_and_the_first_batch_kinds_do_not` counts a look
  drawn by `hearth::render` as drawn elsewhere, and `looks::render` no longer draws this one.
- `parity_all_content.rs`: lit at its first moment, about 300 of 64 by 36 pixels over 4 of 255.

Goldens and pinned pictures: none shows the candle (`tests/golden/cases/`, `docs/images/`,
`crates/lumap-render/tests/`). No golden changes. `docs/images/looks/` has no candle picture yet.

## To check by hand in the app

- Library, Looks, Candlelight: on a square, a tall and a wide surface. Is it a candle at a glance?
- Is the slower sway still alive at speed 1? It had to be slowed to be safe at speed 10.
- "Move with the music" on: the light round the flame breathes, the flame stays steady.
- `generator_costs` in release before and after; `render_look_previews`, and look at the candle's sheet.
- The Candlelight scene of the show maker on two surfaces: candles on the small one.

## To check on the real rig

- The wick reads as dark in the flame at the size of a picture frame, and the wax is seen at all: it
  is dim beside the flame.
- On a door the lower wax is about a tenth of full signal: is it there, or does it vanish in the room's light?
- The flame is the brightest thing on the surface, and no part of it reads as plain white.

## Least sure of

- Not compiled. The likeliest trips: the test file's `super::super::super::` path, `mod candle;` inside
  `hearth.rs` finding `hearth/candle.rs`, and clippy's pedantic lints on the maths.
- `it_is_a_whole_candle_of_the_same_shape_on_any_surface` allows one step of 255 between shapes.
- The rise count holds at the frame rates looked at (30 a second) and up to 128 pixels; the show
  draws 256. It was at most 3 at every size tried and the motion does not depend on the size.
- Tests in crates not read that might count the light of this look by number: a search for its name
  and kind found none.

## Left on the to-do

- Building, running and looking at it.
- New to-dos: `looks-campfire-with-tongues-and-sparks`, `looks-northern-lights-with-rays`,
  `looks-rain-on-glass-with-drops`, `looks-cherry-blossoms-from-a-branch`, and
  `looks-music-breath-is-never-a-flash` (the 30 % dip that every look in `nature.rs` still gets).
- `todo/looks-walls-doors-and-windows.md` says "Rain on glass" is in this to-do; it is now in
  `looks-rain-on-glass-with-drops`. Left alone, as another writer may hold that file.

## Lines the lane must add

- `CHANGELOG.md`: "Candlelight is now a wax candle with a dark wick, and a show saved with it shows the
  new one. It sways more slowly, and with *Move with the music* its glow breathes instead of the whole
  picture dimming."
- `docs/design/looks.md`, the Candlelight row, if wished: "One wax candle in a soft glow".
- `docs/design/media.md`, the Generator row: Candlelight now answers the beat in its own way, so it no
  longer belongs to "every other pattern dims a little between beats".

## Second reading

By someone who did not write it, on 2026-12-22. Read, not built or run. Numbers come from a second
throwaway copy, in C, written from the Rust and not from the writer's copy.

Compile, by reading:

- `mod candle;` in `hearth.rs` finds `hearth/candle.rs`; its `#[path]` test file is found beside it, and
  `super::super::super::` from there is `generator`, where the three names imported are.
- `GeneratorKind::Candle` is claimed by `hearth::render` alone. `architectural::render` is asked before it
  and does not have it; `nature.rs` keeps no arm, no `flicker` and no unused import. Nothing else in the
  workspace called either.
- No pedantic lint found by eye. Likeliest to be refused if any is: arithmetic lints in `candle.rs`.

Why the 30 % dip no longer applies: `render_live` asks `moving` first and returns what it draws;
`moving` includes `hearth::render`. The line that dims the tint by `pump()` is after that return, so only a
look no module of `moving` draws reaches it. `render_tuned` adds nothing: the candle has no dial, and with
the hour set `render_told` declines it and it goes to `render_live`. `Candle::at` reads `pump()` itself,
once: at its lowest, 0.7, the halo keeps 55 % and the flame 98 %. No pixel changes by more than 0.036.

Four checks:

1. FLASH. The writer's drawing was within the rule but at its limit: at 256 a side and speed 10, 143
   pixels rose three times in a second with no music and up to 695 with the worst pulse there is (each
   pixel given whichever end of the pulse hurts most, on every frame). The cause is the lean: a point in
   the middle of its swing is lit twice each way round. **Changed**: lean 0.024 at 0.55 and 0.004 at 1.1 to
   0.018 at 0.45 and 0.003 at 0.8; slow burn 1.3 to 1.0; shimmer 0.008 to 0.006. The height is as written.
   Counted again with that worst pulse, 30 pictures a second, 8 to 12 s, from 0 s and 300 s:

   | Size | Speed | Most in a place (8 / 16 / 32 across) | Pixels with 2 | with 3 | with 4 |
   |---|---|---|---|---|---|
   | 256x256 | 10 | 1 / 2 / 2 | 1628 | 6 | 0 |
   | 256x256 | -10 | 1 / 2 / 2 | 1630 | 5 | 0 |
   | 256x256 | 4 | 1 / 1 / 1 | 2 | 0 | 0 |
   | 256x256 | 1 | 1 / 1 / 1 | 0 | 0 | 0 |
   | 181x362 | 10, -10 | 1 / 2 / 2 | 809 | 2 | 0 |
   | 512x128 | 10, -10 | 0 / 0 / 1 | 400 | 0 | 0 |

   So two in any place, and three in a handful of single pixels, with any music. The same at 60
   pictures a second, and over three minutes at 96 a side. Not claimed: two in every pixel.
2. WHITE. Blue never passes 193 of 255 with a white tint; the mean light is 2.6 % of full on a square. The
   flame is 254 or 255 in red at its heart, the wax 104 at 0.30 and 24 near its foot on a door.
3. EASING. It has no loop, no round and no song lock (`cycle` is `None`): sums of sines, carried on by
   `Phase` when the speed changes. The halo ends at nothing; the wax fades before its foot.
4. LOOPS. `wall_tests.rs` is untouched and its candle part holds in the copy: edge all black, 254 and 255
   red at (128, 160), 66 % black against the 40 % asked. `flash_tests.rs`, `looks.rs`, `helpers_tests.rs` and
   `mod.rs` were read against it: nothing in them minds.

The moved test, assert by assert:

- Height 0.40 to 0.52 is now 0.41 to 0.49, lean under 0.05 now 0.03, burn 0.78 now 0.90: all tighter.
- Red over 200 at one point of the flame at 3 s: now three points at three moments. Same bound.
- Black at the sides (pixels 2 and 93 of 96) and in the corners: "the whole edge is black" covers the corners
  but was **weaker** at the sides, as it looked only at the outermost pixel. **Fixed**: every pixel over
  0.38 of the short side from the middle must be black as well, on all three shapes, alpha included.
- Belly wider than near the tip, and something at the tip: same threshold (150 of 255 in green), measured
  further up (0.10 above the middle, was 0.06), at three moments. The wick lies below both rows.

Also changed: the speed 10 test now allows two rises in a pixel, not three. At its size (48 a side) the
copy counts two after the change, and three with the writer's numbers, so it fails if the margin is lost.
`looks-music-breath-is-never-a-flash` names the other branch's id for the same fault. Every number asserted
in `candle_tests.rs` was compared with the copy; none is near its bound.

Left: the sway is slower and a quarter shorter than written, so "is it alive at speed 1?" matters more.

Verdict: ready for the proving lane.
