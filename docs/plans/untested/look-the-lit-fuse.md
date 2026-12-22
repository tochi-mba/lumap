# The lit fuse (look)

Written 2026-12-22 by reading. Not compiled, not run by cargo, not seen in the app. The drawing's
sums were copied by hand into a throwaway Python script to look at pictures and to choose the
tests' numbers; that script is not the Rust code and proves nothing about it.

## Files changed

- `crates/lumap-sources/src/generator/library/lit_fuse.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/lit_fuse_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, and an arm in
  `render` and in `render_dialled`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::LitFuse`, `lit_fuse` in a file.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Edges, label, the dial
  ("Seconds to burn (10 to 600)", 45 as it comes), `has_beginning`.
- `crates/lumap-core/src/looks.rs`: the look, at the end of the Edges group.
- `crates/lumap-core/src/looks_tests.rs`: the count (60), and the list of looks that move with music.
- `crates/lumap-core/src/project/tests.rs`: `GeneratorKind::ALL.len()` is 64.
- `crates/lumap-core/src/project/dial_tests.rs`: it is in the list of looks with a dial, it
  has a beginning, and one new test of the dial.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` change: the kind is written as a word in the `pattern` field, no older file
holds it, and nothing about older files is read differently. An older lumap cannot open a show
that uses it, as with every look added before.

The change sits on the groundwork commits that let a Library look be told its dial and that count
this folder in `generator/looks.rs`; without those it does not compile and pass.

## Tests written

`cargo nextest run -p lumap-sources generator::library::lit_fuse`

- `after_start_again_the_spark_reaches_the_end_exactly_when_the_time_is_up`: through
  `GeneratorSource` and its restart count, as the show does it.
- `the_spark_runs_steadily_then_slows_to_a_stop_at_the_end_of_the_last_side`
- `the_endings_take_turns_and_each_is_what_it_says`
- `it_is_never_white_and_mostly_black_and_lights_little_at_full`
- `nothing_brightens_in_one_step_up_to_the_sliders_top_speed`
- `no_place_flashes_three_times_a_second_at_speed_10_with_a_fast_song`
- `it_comes_round_and_every_part_starts_from_nothing`
- `a_beat_throws_the_embers_and_makes_nothing_brighter`
- `it_draws_at_any_shape_the_same_each_time_and_ends_in_black`
- `the_dial_sets_how_long_it_burns_as_the_show_draws_it`
- `a_fuse_of_ten_seconds_and_one_of_ten_minutes_end_on_time_too`

`cargo nextest run -p lumap-app the_lit_fuse_goes_on_a_surface_and_starts_again_from_its_settings`

`cargo nextest run -p lumap-core the_lit_fuse_burns_from_10_seconds_to_10_minutes_and_45_seconds_as_it_comes`

Changed tests: `cargo nextest run -p lumap-core looks project`

### The four checks for people

1. **Three rises a second.** The spark burns steadily; nothing in the drawing twinkles. Lights are
   laid over one another by taking the brighter, never added. Each large light (spark, burst, flag,
   candle) rises once and falls once in a round of 59 s, which is 5.9 s at speed 10, the fastest
   any look runs. A beat moves the embers and adds no light. What does come and go faster is a
   single ember passing a pixel, about 4 pixels across at 256: at speeds near 10 a pixel beside the
   spark may see more than three embers a second. Measured by place, as `flash_tests` measures, it
   is far under a tenth of full light. So `flashes_per_second` has no entry for it.
   The one thing that can hurry the endings is a hand on the dial late in a show: how long it
   burns decides where in its round the look is, so sweeping the dial skips through rounds. That
   cannot make a flash either: at no moment are 16 of 64 places lit by a tenth of full light (the
   Python copy gave 8 at most, the flag), and a test holds it there.
2. **Nothing white.** The hottest colour is held at `HOT`, whose blue is under 0.79 even with a
   white tint; the flag is a little over half light. The test asserts it over three whole rounds.
3. **Eased.** The burst swells over half a second (the to-do said a quarter; at speed 4 a quarter
   would be two pictures). The next cord is laid over two seconds before the round ends, so the
   last picture is the first. Start again in the middle is a cut, as it is for Tetris: it goes to
   the dim cord, so it is a drop in light, never a rise worth the name.
4. **The tests that loop over every look or kind**, as read:
   - `looks_tests.rs`: unique name, has a look, speed and colour in range, label is the look's name,
     ids are plain, no beat cycle (it has no `cycle`). The list of dancing looks was extended.
   - `dial_tests.rs`: the list of looks with a dial was extended.
   - `project/tests.rs`: the count and unique labels. `flashing.rs`: no rate, left alone.
   - `flash_tests.rs`: speed 10 for 3 s is the first 30 s of the look, only the small spark.
   - `wall_tests.rs`: at 12 s and 20 s it is a steady part of the burn. It is square until told.
   - `generator/mod.rs`: the same picture twice, moves between 1.25 and 2.3 s, tint and alpha by
     `Canvas::paint`, silence draws the plain look, takes the shape asked for. Its cost is compared
     at about 1 to 2.5 s, before any ending, so the burst's cost is not in that test.
   - `helpers_tests.rs`: told nothing it is `render_live`. Its dial is whole, so its default is
     exactly 45 and draws the same picture.
   - `generator/looks.rs`: drawn by the Library's folder, which it now asks.
   - `parity_all_content.rs`: drawn at the show's first moment, when only the dim cord is up. It
     needs 20 lit pixels of 64 by 36; the sums give several hundred, if the shrinking keeps it.
   - The app's `looks_tests.rs`: names other looks; the new test is this one's.

## To check by hand in the app

- Library, Looks, Edges: the tile reads at its size, spark on the top edge, glow behind it.
- On a door, a shelf and a square: the cord runs right round, the letters read, the candle is upright.
- Its settings show Start again; a press lights a new fuse on the wall as well.
- Move with the music on, a song playing: the embers jump on the beat and nothing pulses.
- Wait for all three endings (59 s each at speed 1), then the same at speed 4.
- Time a frame of the burst in a release build at 960 by 540: 56 sparks of three lights each are
  the dearest moment.

## To check on the real rig

- Whether the unburnt cord (about a sixth of full light) can be seen at all from across the room.
- Whether the burst is a bang or too gentle. It is kept soft on purpose; the sparks carry it.
- Whether the "gone out" pause of 1.8 s is long enough to fool anybody.
- The cord against the real edge of a door: it runs a twentieth of the short side in.

## Least sure of

- Every number in the tests comes from the Python copy. The likeliest to need another look: the
  0.1 a place in `nothing_brightens_in_one_step_...` (the copy gave 0.077) and the pixels named in
  `the_endings_take_turns_...`.
- `#[path = "lit_fuse_tests.rs"]` inside `library/lit_fuse.rs` is taken from the folder the file is
  in, as `door.rs` does it; not tried one folder deeper.
- `super::super::super::{render_live, render_sized, GeneratorSource}` in the tests module, and
  `nature::blackbody`, `scratch::give_dots` and the private `hash` from inside `library/`.
- Clippy pedantic was read for, not run.
- The app test clicks Undo, Redo and Start again by their labels, and expects the first press of
  Start again to be counted as 1 in the project.
- 24 embers and not the to-do's forty: fewer pass any one pixel.
- Moving the dial while it burns moves the spark at once, and late in a show may land it in
  another round. Start again puts it right. Smoothing that needs memory, which a look has not.
- The endings take turns in order, so the first after Start again is always the burst.

## Left on the to-do

- **It does not start from the beginning by itself** when it is put on a surface or when a cue fires.
  The to-do says it always does; the code has only the Start again count, and `cues::capture`
  does not store it. Until then a person presses Start again, or sends `/source/<id>/restart`.
- The hint "Lights the fuse from the start": Start again has one hint for every look.
- The renders through `lumap render`, the timings, the guide, the
  changelog and the counts of looks in the README, the docs and the site.

## Line for the looks page

**The lit fuse**: a fuse fizzes all the way round the frame, slows down, seems to go out, and then
ends in a burst of sparks, a flag that says BANG, or a candle lit in the middle.
