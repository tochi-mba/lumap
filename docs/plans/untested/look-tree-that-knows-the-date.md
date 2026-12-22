# The tree that knows the date

Written 2026-12-22 by reading. Not built, not run, no picture of it has been looked at.

**It needs one arm in a file this change was not allowed to touch.** `render_tuned` in
`crates/lumap-sources/src/generator/helpers.rs` is where a look is handed its dial and the
date. Without the arm below the look is always the tree of 20 March: its dial and today's date
do nothing, and `the_show_reaches_it_through_its_dial_and_its_date` fails, on purpose. Add it in
the same merge, before the `_ =>` arm:

```rust
(GeneratorKind::DateTree, Tuning { dial, hour }) if dial.is_some() || hour.is_some() => {
    library::date_tree::tuned(t, Canvas::new(width, height), color, pulse.clamped(), dial, hour)
}
```

and `library` in that file's `use super::{architectural, door, library, nature, render_live, window};`.

## Files changed

- `crates/lumap-sources/src/generator/library/date_tree.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/date_tree_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the module and its arm. It is
  `pub(super) mod`, not `mod`, so that `helpers.rs` can reach `tuned`.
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
- `the_show_reaches_it_through_its_dial_and_its_date` (fails until the arm above is in)
- `it_grows_from_nothing_and_no_moment_of_the_year_is_a_cut`
- `it_fits_a_door_a_shelf_and_a_square_and_stands_on_the_bottom_edge`
- `nothing_is_pure_white_and_pale_things_are_small`
- `no_place_brightens_more_than_three_times_a_second_at_ten_times_the_speed`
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
- The cache is one lock over six sizes. More than six sizes at once would work the branches out
  again every frame.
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
