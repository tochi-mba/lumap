# look-a-cloud-of-its-own

Written 2026-12-22 by reading. Not built, not run. This is the first part of the to-do: the storm
(its default mood), whole. The mood dial and the weather widget are left (see the end).

The formulas were copied into a throwaway Python script to choose the numbers and to look at the
picture. That script is not in the repository, and it proves nothing about the Rust.

## Files changed

- `crates/lumap-sources/src/generator/library/cloud_of_its_own.rs` (new: the drawing)
- `crates/lumap-sources/src/generator/library/cloud_of_its_own_tests.rs` (new: its tests)
- `crates/lumap-sources/src/generator/library/mod.rs` (its `mod` line and its arm)
- `crates/lumap-core/src/project/source_types.rs` (`GeneratorKind::CloudOfItsOwn`,
  `cloud_of_its_own` in a file)
- `crates/lumap-core/src/project/generators.rs` (`ALL` is 64, category Nature, label, and
  `cycle`: 8 seconds, 16 beats)
- `crates/lumap-core/src/project/flashing.rs` (`flashes_per_second`: 1.0 at speed 1, so it is
  never drawn faster than speed 3)
- `crates/lumap-core/src/looks.rs` (one `Look`, at the end of the Nature looks)
- `crates/lumap-core/src/looks_tests.rs` (60 looks; the pinned list of looks that move with the
  music)
- `crates/lumap-core/src/project/tests.rs` (`ALL.len()` is pinned there too: 64)
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` (one test)
- `todo/look-a-cloud-of-its-own.md` (what is left)

**A line another crew has to add, or an existing test fails.**
`the_look_generators_render_and_the_first_batch_kinds_do_not` in
`crates/lumap-sources/src/generator/looks.rs` lists the modules that draw kinds of their own and
does not know `library`. Every look in this folder needs this once, after the `seasonal` line:

```rust
                .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))
```

No match on `GeneratorKind` without a `_` arm was found outside `generators.rs`. `SCHEMA_VERSION`
is not changed: the kind is a new name in an enum, so every old file reads as before. An older
lumap refuses a file that uses it, as with every look added so far.

## Tests written

All but the last: `cargo nextest run -p lumap-sources generator::library::cloud_of_its_own`

- `the_water_never_passes_a_fifth_of_the_height_and_drains_away`
- `the_lightning_is_one_soft_glow_in_eight_seconds_at_a_quarter_of_full_light`
- `the_music_makes_the_lightning_stronger_and_a_beat_changes_nothing`
- `no_pixel_brightens_more_than_three_times_a_second_at_the_fastest_with_music`
- `nothing_is_near_white_and_most_of_the_picture_is_black`
- `it_comes_up_softly_and_the_round_comes_round_without_a_jump`
- `it_rains_itself_down_to_a_wisp_that_looks_pleased_under_a_rainbow_and_grows_back`
- `it_wanders_a_shelf_and_stays_inside_every_picture`
- `the_same_moment_is_the_same_picture_at_any_size`

In the app: `cargo nextest run -p lumap-app the_cloud_of_its_own_goes_on_the_chosen_surface`

Changed pins: `cargo nextest run -p lumap-core looks project`

### The four checks for a room with people in it

1. **Brightness rises at most three times a second.** By how it is drawn, at speed 1:
   - a lane of rain passes one drop every 1.7 s, and lanes never overlap;
   - rain is not drawn where the cloud bobs or where the waves reach, so no place gets both;
   - the lightning glows once in 8 s, risen over 0.6 s, and fades out before the cloud's edge;
   - the two waves on the water take 6 s and 9 s.

   `flashes_per_second` then holds the look at speed 3: any place sees at most two drops in a
   second, and the lightning rises over 0.2 s. The beat (`beat_hit`, `beat_phase`, `env`) is not
   read at all. Only `bass`, the slow swell, is, and only for how strong a glow is. There is no
   limiter in the look.
2. **Nothing is white.** Overlapping lights take the brighter of the two and never add. The
   brightest thing is the cloud, by the numbers at most 0.87 of full light. The test asserts 225
   of 255 at most, and over half the picture true black.
3. **Eased.** It comes up from about a third of its light over two seconds. The rain, the water,
   the boat, the sun and the rainbow each fade or grow. The round (180 s) ends in the state it
   began in, and the drops, waves and drift do not restart with it.
4. **The tests that loop over every look or kind**, read one by one:
   - `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: as in 1,
     and a drop is far under a quarter of the picture.
   - `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round`: nothing restarts at 12 s or 20 s.
     `a_scene_from_a_tall_photograph_is_drawn_tall`: its own size is the square 256.
   - `generator/mod.rs`: a pure function of time and music, moves between 1.25 and 2.3 s, keeps
     the tint and alpha (`Canvas::paint`), draws the size asked for; quiet music is the same
     picture. `no_generator_costs_many_times_what_the_others_do` is timed: expected to pass, not
     known.
   - `helpers_tests.rs`: it has no dial, so `render_tuned` falls through to `render_live`.
   - `generator/looks.rs`: fails until the line above is added.
   - `looks_tests.rs`, `project/tests.rs`: the three pinned lists are changed.
     `project/dial_tests.rs`: no dial, no beginning, no hour, so its lists stand.
   - `project/flashing.rs`: 1.0 at speed 1 gives a fastest speed of 3 and at least 8 beats a
     cycle, under the 16 it comes with.
   - `parity_all_content.rs`: only needs over 20 lit pixels at 64 by 36 on the first picture,
     which is the dim one: about 200 by the script.

## To check by hand in the app

- The tile in Library, Looks: does it read as a cloud raining at that size? It has no face when
  it is that small, on purpose.
- Put it on a square, a shelf and a door and watch a round at speed 3 (one minute).
- `lumap render` at the three shapes, at about 3, 50, 96, 122 and 150 seconds.
- With a song the show maker has listened to: a glow starts on a beat, every sixteenth.
- Set the speed to 4: the settings say it is held at speed 3.
- Release-build frame time at 960 by 540, 600 frames: median, worst and first. The target is 8 ms.

## To check on the real rig

- The rain on a real frame: fat enough from across the room?
- The water sits on the frame's real bottom edge.
- The lightning in the dark is a glow, and nobody flinches.
- The cloud's cool grey on a painted wall, and on a round lamp whether its top is cut off.

## Least sure of

- That it compiles. What a compiler or clippy might refuse first: the array of six functions in
  `it_comes_up_softly_...`; `g.size`, a private field of `GeneratorSource`, set from a module two
  levels down; a `&Arc<Frame>` handed to a closure that takes `&Frame`.
- `no_pixel_brightens_...`: the script counted three at most at speed 3, which is the limit, so
  there is no room to spare. It was three because two drops and one edge can meet in a second.
- A look held to a song runs at the song's pace, not at its speed. At the fewest beats allowed
  (8, not the 16 it comes with) a song over 180 beats a minute draws it faster than speed 3.
  That holds for every look with a cycle; it is `SongLock`'s, and not changed here.
- Set over speed 1, `drawn_pulse` hands it the music softly, so the lightning hardly answers.
- At speed 0 from the start it is held on its first, dim picture.
- `drawn_pulse`, `SongLock` and `configure_project` were read, not tried.
- That "a cloud, a third of the surface wide" is right: it is 0.4 of a square, at most 0.66 of
  the short side on a wide surface.

## Left on the to-do

- The moods (drizzle, snow) and their dial; following the weather widget, and its words in the
  settings. Both need files this change may not touch: `generator/helpers.rs` for the dial,
  `source_set.rs` for the words. Nothing in the app offers them yet.
- The UI test for the dial and for the words about a missing widget.
- `docs/design/looks.md`, the changelog, What's new, and the count of looks in words.

Claims in the to-do that are not so:

- `configure_project` cannot read the widget for a look as it stands: `GeneratorSource` does not
  implement it.
- `brightest` and `black_share` are private to `wall_tests.rs`, so the asserts here have their own.
- Three lists it does not name are pinned as well: `ALL.len()` in `project/tests.rs`, the looks
  that move with the music in `looks_tests.rs`, and the modules in `generator/looks.rs`.

## Line for the looks page

**A cloud of its own**: One small cloud rains itself down to a wisp over rising water and a paper
boat, then the sun and a rainbow come out and it grows back.
