# The tree that knows the date

Written 2026-12-22 by reading. Not built, not run, no picture of it has been looked at.

It is told its dial and the date by its arm in `library::render_told`
(`crates/lumap-sources/src/generator/library/mod.rs`); `helpers.rs` is not touched.

## Files changed

- `crates/lumap-sources/src/generator/library/date_tree.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/date_tree_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the module, its arm in `render`
  and its arm in `render_told`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::DateTree` (`date_tree`).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), dial, beginning, hour, group, name.
- `crates/lumap-core/src/looks.rs`: the look, last of the Seasonal ones.
- Lists and counts pinned by tests, each by one: `crates/lumap-core/src/looks_tests.rs` (60
  looks, the ones that move with the music), `crates/lumap-core/src/project/tests.rs` (64 kinds,
  the seasonal ones), `crates/lumap-core/src/project/dial_tests.rs` (the looks with a dial).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: the kind is a new unit variant of an enum written in snake case, no
field changed, and no old file holds the new word. An older lumap cannot read a show that uses it,
as with every look added before.

No other `match` over `GeneratorKind` in `crates/` or `xtask/` lacks a `_` arm: only `category`
and `label` in `generators.rs` do.

## Tests written

`cargo nextest run -p lumap-sources generator::library::date_tree`

- `four_dates_are_told_apart_at_a_glance` (15 January, 20 April, 10 July, 25 October; 256 and 96 px)
- `a_bare_tree_in_january_has_snow_and_a_robin_on_it`
- `the_last_night_of_the_year_meets_its_first_morning`
- `it_runs_through_a_whole_year_and_stops_at_the_day_of_the_show`
- `the_show_reaches_it_through_its_dial_and_its_date`
- `it_grows_from_nothing_and_no_moment_of_the_year_is_a_cut`
- `it_fits_a_door_a_shelf_and_a_square_and_stands_on_the_bottom_edge`
- `nothing_is_pure_white_and_pale_things_are_small`
- `no_place_brightens_more_than_three_times_a_second_at_ten_times_the_speed`
- `its_day_dragged_from_end_to_end_in_a_second_is_no_flashing`
- `no_snow_lies_across_the_upright_trunk_where_its_pieces_meet`
- `at_rest_it_lives_and_the_music_stirs_it_but_a_beat_alone_does_not`
- `the_trees_kept_are_few_and_the_same_as_new_ones`

`cargo nextest run -p lumap-core the_date_tree_holds_a_day_or_follows_today_and_can_start_again`

`cargo nextest run -p lumap-app the_tree_that_knows_the_date_is_put_up_has_its_dial_and_starts_again`

### The four safety checks

1. **Brightness never rises more than three times a second.** The sway (0.5 rad/s) and the shiver
   (1.3 rad/s) together come round under 0.29 times a second, the glints 0.14, the robin's hop
   0.11; at speed 10, the fastest lumap runs, that is under 2.9, 1.5 and 1.2. The year brightens
   a place at most for the blossom, the leaves, the autumn colour and the snow, and at speed 10
   it takes 5.2 s. `beat_hit` and `env` are not read at all; only `bass`, the slow body of the
   last bar, is. So `flashes_per_second` stays `None` for it.
2. **Nothing is white.** Colours are laid over each other, never added, so no part of a pixel can
   pass the brightest ink, 0.92 of full (235 of 255). Asserted, with a cap on the pale area.
3. **Eased.** It grows from nothing; leaves open by size, let go over three days, and those in the
   air fade in and out. At rest the day moves on by the second, so midnight is no step. It has no
   loop. One exception: `Start again` goes from a full tree to nothing at once, as it does for
   Tetris; a picture that depends only on the time cannot fade what was there before.
4. **The tests that go over every look.** Read, and why it should pass:
   - `looks_tests.rs`: it has a look; the name is unique and equals the label; the id is
     `look-the-tree-that-knows-the-date`; it is not Classic, so not in the list of plain kinds.
   - `dial_tests.rs`: the label is ASCII and the default is 0. `project/tests.rs`: label unique.
   - `flashing.rs`: no rate, so never held.
   - `flash_tests.rs`: point 1.
   - `wall_tests.rs` `no_look_jumps_where_its_loop_comes_round`: 12 s and 20 s are in the middle of
     the run, which is continuous; square until told its place.
   - `generator/mod.rs`: same input, same picture; between 1.25 s and 2.3 s at 32 px the trunk is
     still growing, so it "animates"; red at nought stays nought; it draws at the size asked for;
     its branches are kept, so only the first frame pays for them.
   - `helpers_tests.rs`: told nothing, or its dial at 0, it is the same picture.
   - `parity_all_content.rs`: only that every look renders at 64 by 36.

## To check by hand in the app

- Library, Looks: the tile reads at its small size, and its long name fits.
- Put it on a surface, press `Start again`, watch the minute: does it slow down into today?
- Drag the day from 1 to 365: the seasons follow, and nothing pops.
- With a song on, the leaves shiver and more let go; it should not look nervous.
- Frame time in a release build at 960x540: median, worst and first frame. The guess is 2 to 5 ms
  and is not measured.

## To check on the real rig

- On a door: does it stand on the door's bottom edge, and is it tall rather than stretched?
- On a shelf back, wide and low.
- In January, from across the room: are the twigs, the snow and the robin worth looking at?

## Least sure of

- That it is beautiful. The shape of the tree, the colours and the days were chosen without seeing
  one picture.
- The thresholds in the colour tests (a twentieth of the picture, half as much on other dates, the
  robin's few pixels at 96 px) are worked out on paper. If one fails, look at the picture first.
- That the slider's text can be found by `query_all_by_label`.
- A look put on a wall while the show clock is past a minute starts at rest on today: a source's
  clock is the show's. Only `Start again` (or its address in a cue) runs the year. The to-do says one press puts it
  on; it does not say the year then runs, and I changed nothing about it.
- At speed 0 from the start of a show it stays at its first moment, which is an empty picture.
- The cache is one lock over sixteen sizes. More than sixteen at once would work the branches
  out again every frame.
- Compiler: `Shoot` is not `Copy` and its fields are copied out of `shoots[next]` by pattern;
  `flat` is a closure handed `&&Limb`.

## Left on the to-do

- **South of the equator.** `ShowHour` carries the date and the sun's times but not the place, so
  the look cannot know. It needs a field there (`south: bool`, set in `ShowHour::at` from
  `place.latitude < 0.0`) and `+ 182.5` days in `stops_at`. Until then the year is the northern one.
- The line in its settings, "Tell lumap where you are and the seasons will fit", which is only true
  after that.
- "A few let go on a beat": they let go with the music's slow swell instead, so no beat is a flash.
- The dial's label is "Day of the year, 0 is today", as Window light says it, not the to-do's
  "Day of the year (today, or held anywhere)", which would not say that 0 is today.
- The word search (`looks/occasions.rs`): "winter", "autumn" and "spring" do not find it.
- Four renders by hand at door, shelf and square; the frame times; the docs, the counts in words
  and the changelog.
- The audit's question of who owns Christmas: this look owns none of it. It has no lights and no
  star, only the season's snow and a robin.

## Line for the looks page

**The tree that knows the date**: a tree grows up the door, runs through a whole year in a minute
and stops at today, with the blossom, leaves, bare twigs or snow of the day it is.

## Second reading

Read 2026-12-22 by an agent that did not write it. Nothing was built and no Rust was run. As well
as reading, the drawing was copied by hand into a throwaway Python script (not in the repository) to
get numbers and pictures. The script is a model of the code, not the code: what it says is a
strong hint, never a test result.

**Verdict: ready for the proving lane.**

### Fixed in the second commit

- `generator/library/mod.rs`: the tree's arm in `render_told` (dial and hour); plain `mod date_tree;`.
  `helpers.rs` untouched. `date_tree.rs`: `tuned` is `pub(super)`.
- `date_tree.rs`, `wood`: every piece of branch ends in a round cap, and the cap's top was lit and
  snowed on, so in January a bright band of snow lay across the upright trunk at each joint (seen
  in the script's pictures). Shade and snow now come only from how far across the branch a pixel is.
  New logic, three lines; new test `no_snow_lies_across_the_upright_trunk_where_its_pieces_meet`.
- `date_tree.rs`: sixteen sizes kept, not six (about 1 MB each, 16 MB at most).
- `date_tree_tests.rs`: the counting of rises became `most_rises`, so that a drag of the day can be
  counted too: `its_day_dragged_from_end_to_end_in_a_second_is_no_flashing`. Both now also ask for at
  least one rise, so a black picture cannot pass.

### The path of the dial and the date

`GeneratorSource::frame` builds `Tuning { dial, hour }` (the hour only as `knows_the_hour`) ->
`helpers::render_tuned`, where no named arm takes `DateTree`, so the arm for "a dial or an hour is
set" -> `library::render_told` -> `date_tree::tuned`. With neither set: `render_live` ->
`moving` -> `library::render` -> `draw`, which is `tuned(.., None, None)`. A dial at its default (0)
and no hour is the same picture. `knows_the_hour` is read in one place in the program,
`generator/mod.rs`; nothing else needs an arm. The dial sets no length, so `dial_sets_its_length`
stays false for it.

### The four checks

1. **FLASH: passes.** The app holds speed to 10. There: sway 0.80 a second, shiver 2.07, glints
   1.43, the hop 1.11. The writer added the sway and the shiver to 2.87; what counts is the faster of
   them. A leaf moves by at most half its length, so a place barely changes. Falling leaves: 24
   places in the air, each a fall in 0.7 to 1.1 s, about 27 falls a second over the whole picture, so
   about four a second pass through a strip an eighth wide; one leaf is under a twenty-fifth of such
   a place, far under the tenth of full light that counts. In the script, by `flash_tests.rs`'s
   rule: 1 rise a second at worst during the run, none at rest. Single pixels do pass three: at
   worst 2.3 % of them, 2 May with loud music, up to six; the rule counts a quarter of the picture.
   `Start again` cuts a full tree to black: a fall, by a person's own press (or cue). The tree then
   takes eight seconds to grow.
   Dragging the day end to end in a second: 2 rises. There and back within one second: 4, in 2 of
   64 places; in a second and a half, 3.
2. **WHITE: passes.** Everything is laid over, never added; the brightest ink is 0.92 (235 of 255),
   and that only in the glints. Asserted at 236, with the pale area under a tenth.
3. **EASING: passes, one exception.** It grows from nothing; leaves open, let go and fall by fades;
   a falling leaf is at nought when its place starts another; it has no loop; midnight is no step.
   The exceptions are a person's: `Start again`, and a dial set in one step.
4. **LOOPS: passes by reading** each test that goes over every look or kind, and the three pinned
   lists. "snow", "football" and the other searches in `occasions_tests.rs` do not match its blurb.

Nothing is copied: the tree, the robin and the snow are ovals and line pieces drawn by this code.
There is no falling snow, only snow that lies.

### Compiler

- The pattern on `shoots[next]` binds only `Copy` fields: a copy, not a move. Allowed.
- `flat(a)` with `a: &&Limb`: the closure's parameter is written `&Limb`, so the argument is coerced.
- No function is near 100 lines.
- Most likely to be rejected, if anything: function items and closures as `fn` pointers inside
  tuples in an array (two tests), and `most_rises`'s types, all left to inference.

### Cost

Working the branches out touches about 52,000 pixels at 256 by 256 (32,000 to 40,000 on a shelf or a
16:9 wall): a few milliseconds, guessed. Past the number of sizes kept, each source would pay that
every frame, one after another under the one lock. One source has one size, so sixteen needs fifteen
separate copies of this look in fifteen shapes. In April each of 400 blossoms asks an `atan2` and a
`cos` a pixel: measure the frame time then, not only in July; `generator_costs` sees only the trunk.

### Risks left

- **The Library's tile is a nearly bare brown tree** once the app is a minute old: a tile is told no
  date, so it is 20 March, before the blossom and after the snow. The to-do asks for today's
  season there. Telling it the hour belongs to `content_previews.rs`, another crew's file.
- In the script `a_bare_tree_in_january_has_snow_and_a_robin_on_it` found 31 snowy pixels at 96 px
  where it needs more than 24: the thinnest margin of all. The other thresholds have room.
- Undo after `Start again` puts the old number back, which is a new number to the source, so the
  year runs once more. Tetris does the same; not this change's.
- A show file edited by hand to a speed under nought draws nothing: the clock runs backwards from
  the beginning.
