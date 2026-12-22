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
- `nothing_brightens_in_one_step_at_the_top_speed_any_address_gives`
- `the_burst_is_too_dim_to_be_a_flash_however_fast_it_comes`
- `no_place_flashes_three_times_a_second_at_speed_10_with_a_fast_song`
- `it_comes_round_and_every_part_starts_from_nothing`
- `a_beat_throws_the_embers_and_makes_nothing_brighter`
- `it_draws_at_any_shape_the_same_each_time_and_ends_in_black`
- `the_dial_sets_how_long_it_burns_as_the_show_draws_it`
- `a_dial_dragged_from_end_to_end_in_a_second_never_flashes_and_lights_the_fuse_anew`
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
   A hand on the dial cannot hurry the endings: moving it lights a new fuse
   (`GeneratorKind::dial_sets_its_length`), which begins as a dim cord. And at no moment are 16 of
   64 places lit by a tenth of full light (9 at most, the flag); a test holds it there.
2. **Nothing white.** The hottest colour is held at `HOT`, whose blue is under 0.79 even with a
   white tint; the flag is a little over half light. The test asserts it over three whole rounds.
3. **Eased.** The burst swells over 1.2 s, the flag drops over 3 s and the flame grows over 2 s
   (see Second reading). The next cord is laid over two seconds before the round ends, so the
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
  0.1 a place and 0.01 in all in `nothing_brightens_in_one_step_...` (a copy gave 0.070 and 0.005) and the pixels named in
  `the_endings_take_turns_...`.
- `#[path = "lit_fuse_tests.rs"]` inside `library/lit_fuse.rs` is taken from the folder the file is
  in, as `door.rs` does it; not tried one folder deeper.
- `super::super::super::{render_live, render_sized, GeneratorSource}` in the tests module, and
  `nature::blackbody`, `scratch::give_dots` and the private `hash` from inside `library/`.
- Clippy pedantic was read for, not run.
- The app test clicks Undo, Redo and Start again by their labels, and expects the first press of
  Start again to be counted as 1 in the project.
- 24 embers and not the to-do's forty: fewer pass any one pixel.
- Moving the dial while it burns lights a new fuse at every step. A cue that fades the dial, or
  holds another setting of it, does the same.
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

## Second reading

2026-12-22, by an agent that did not write it. Read, not compiled and not run. The numbers come
from a second, separate copy of the sums in Python, which is not the Rust code.

**Read:** every line of the change as a compiler (paths, what is visible from `library/`,
signatures, `match`es, the pinned lists, lints), and each test that loops over looks or kinds.
Nothing was found there that must be refused. The flag's letters are a small bitmap in the file,
no font.

**Changed:**
- `lit_fuse.rs`: `SWELL` 0.5 to 1.2 s; the flag's cloth drops over `DROP` 3 s (was 1); the
  candle's flame grows over `GROWS` 2 s (was 0.9). The slider stops at speed 4, but an address, a
  cue or the lab may set 10, and there the flag came up in a tenth of a second.
- `lit_fuse_tests.rs`: the test of steps ran at 4; it runs at 10, with the whole picture's limit
  halved to 0.01. The first version fails it by the copy's numbers (0.157 a place, 0.011 in all).
- Merged `crew5/base` 00202ac, and `dial_sets_its_length` names this look, so a drag of the dial
  no longer cuts between moments of different rounds. One new test drags it end to end in a
  second with the flag up, through `FrameSource::configure`, at speeds 1 and 10.

**The four checks:**
1. FLASH: each large light comes up once a round, and the shortest round is 24 s, 2.4 s at speed
   10. At speed 10 the burst swells in 0.12 s of real time, shorter than the 0.3 s asked for: it
   is allowed because it is under `flash_tests`' measure, no place of 64 reaching a tenth of full
   light (0.08 at most) and the whole picture 0.013. The flag takes 0.3 s there, and lights 9 of
   64 places at 0.19 at most; a flash needs 16. Embers: a place swings by 0.04 at most, under the
   tenth that counts; four pixels of 65536 saw more than three in a second with music. Left alone.
2. WHITE: the bluest anything gets is 200 of 255, on points; the flag is 0.58 at most. Asserted.
3. EASING: the end of a round and its start are the same dim cord. Start again and the dial cut to
   that cord, which is a fall in light and not a rise.
4. LOOPS: each looping test was read against it, as listed above. One gate the list leaves out:
   `cargo xtask check-docs` counts looks and patterns from the code, so it fails until the docs
   and README say 60 and 64.

**A build is most likely to reject:** a clippy pedantic lint; a pixel or a number in the tests
taken from Python; the app test's labels.

**Open, and it is the to-do's main point:** the fuse does NOT start from the beginning when it is
put on a surface or when its cue fires. `Look::apply` does not touch `restart_token` and cues do
not hold it. Put on mid-show, it is part burnt until somebody presses Start again. The to-do says
that without this it is not worth shipping, so the to-do stays open.

**Verdict:** ready for the proving lane. The look is not finished: see Open.

## Third reading

2026-12-22, by an agent that wrote neither the look nor the second reader's lines. Read, not
compiled and not run. The numbers come from a third copy of the sums in Python, written from the
Rust source; it is not the Rust code.

**The drag test** goes through `FrameSource::configure` with all seven fields of
`SourceKind::Generator`. It expected the fuse to stand at its beginning just after the last step,
which the settle wait of `crew5/base` (3d4166b, merged here) keeps true; nothing in it expected the
fuse to run on at once. Without `dial_sets_its_length` its last assert fails, since the look would
be minutes into its round. Its count of rises is stricter than `flash_tests`: it needs no fall
between two. Added: the look still waits 0.4 s after the last step, and burns after 0.8 s.

**The burst.** At the sizes a show draws (256 by 256, 341 by 192) the brightest of the 64 places
came to 0.061 over fifteen bursts, and the whole picture to 0.011. "No 64th reaches a tenth" is
true there and NOT at every size: drawn 32 by 32, sparks are a pixel wide and 7 places pass a
tenth, 0.2 at most. A flash needs 16, and it comes once in three rounds, so that is no flash either.
Nothing in the code named the cap, so the glow's strength is now `GLOW`, and
`the_burst_is_too_dim_to_be_a_flash_however_fast_it_comes` holds it under 0.08 at show sizes and
under 16 places at 32 by 32.

**The flag and the candle.** 9 of 64 places at most (0.20 at most), over 0.3 s at speed 10; 2 of 64
over 0.2 s. One ending a round, each light up once; the shortest round is 10 + 14 s, 2.4 s at speed
10, the most `/source/<id>/speed` accepts.

**Start again and the dial** cut to the cord alone: the brightest place is 0.0024. A fall.

The steps in `nothing_brightens_in_one_step_...` came to 0.059 a place and 0.0053 in all at the
moments it looks at (limits 0.1 and 0.01), and the pixels named in `the_endings_take_turns_...`
came out as that test wants them.

**Verdict:** ready for the proving lane. The second reader's Open stands: it does not start from
the beginning by itself when put on a surface or cued.
