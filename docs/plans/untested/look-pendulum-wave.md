# Pendulum wave

Written, not built or run. No Rust here has been compiled. The same formulas were tried in a small
throwaway numpy script (not in the repository): the pictures at 0, 2, 5, 7.5, 10 and 15 s looked
as meant, and the count of brightenings below came from it. That says something about the design
and nothing about this code.

The second reading changed how more than twelve weights swing and how music is heard: where the text
above *Second reading* and that section differ, that section holds, and *Third reading* over both.

## Files changed

- `crates/lumap-sources/src/generator/library/pendulum_wave.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/pendulum_wave_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, the arm in `render`, and
  the arm in `render_dialled` (the first, so it replaces the placeholder body).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::PendulumWave`, last.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Facade, label, dial, `has_beginning`.
- `crates/lumap-core/src/project/flashing.rs`: its rate, so its speed is held (see Safety).
- `crates/lumap-core/src/looks.rs`: the look, at the end of the Facade group.
- Counts and facts pinned by tests: `looks_tests.rs` (60 looks), `project/tests.rs` (64 kinds),
  `project/dial_tests.rs` (it has a dial and a beginning).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

No `SCHEMA_VERSION` bump: the kind is saved by its name (`pendulum_wave`, serde snake case), and no
old file holds that name. An older lumap cannot read a file that does, as with every new kind.
No other `match` over `GeneratorKind` lacks a `_` arm.

## Tests written

`cargo nextest run -p lumap-sources generator::library::pendulum_wave`:

- `all_the_weights_are_in_one_line_at_the_start_and_every_half_minute`
- `a_string_is_as_long_as_the_square_of_its_swing_time`
- `a_round_comes_back_to_the_very_picture_it_started_with`
- `a_shelf_has_three_sets_and_each_lines_up_ten_seconds_after_the_one_before`
- `it_draws_at_every_shape_mostly_black_and_never_white`
- `the_dial_hangs_six_to_eighteen_weights_and_every_number_meets_again`
- `the_same_moment_and_music_draw_the_same_picture`
- `a_weight_rings_as_it_passes_the_middle_and_a_beat_alone_does_nothing`
- `no_place_brightens_more_than_three_times_a_second_at_any_speed`
- `one_weight_more_leaves_every_other_as_it_is`
- `music_that_comes_or_goes_at_once_is_no_flash_by_itself`
- `dragging_the_dial_from_end_to_end_adds_no_flash`

`cargo nextest run -p lumap-app the_pendulum_wave_goes_on_a_surface`:

- `the_pendulum_wave_goes_on_a_surface_starts_again_and_one_undo_takes_it_away`

Counts and shared tests: `cargo nextest run -p lumap-core looks project::` and
`cargo nextest run -p lumap-sources generator::` and
`cargo nextest run -p lumap-render --test parity_all_content`.

### Safety, by the four checks

1. **At most three brightenings a second anywhere.** All strings leave from one point, so each
   weight keeps to its own arc and the weights are sized so that arcs do not touch. A place is lit
   by one weight, twice a swing. Holding the shortest weight to one swing a second means a fourth
   brightening always falls over a second after the first. `flashes_per_second` therefore gives
   3 x 23/30 and `safe_speed`, which every kind already goes through, holds the look at speed 1.3.
   This is that existing hold, not a limiter of its own. The plain average (2 x 23/30, speed 1.96)
   is not enough: a place near the end of a swing is passed twice in quick succession, and the
   numpy count then found places lit four times in a second. At 1.3 it found none, with 6, 12 and 18 weights. Strings do cross
   each other's places, but at 0.14 they are about 2 % of full light, under the tenth that counts,
   and overlaps take the brighter, never the sum. Music only raises a weight as it passes the
   middle, by the slow `bass`; `beat_hit` and `env` are not read.
2. **Nothing white.** Colours run blue, rose, amber; a test holds every pixel under white and
   more than 85 % of the picture to true black.
3. **Eased, and no jump.** Weights never appear or leave; whole swings in 30 s make the loop exact.
   *Start again* does put the weights straight back in line, as it restarts any look.
4. **Tests over every look or kind**, read one by one:
   - `looks_tests.rs`: unique name, has a look, label equals name, still without music.
   - `dial_tests.rs`: added to the pinned list of dials, last as in `ALL`; default in 0 to 1, ASCII.
   - `project/tests.rs`: the count and unique labels.
   - `flashing.rs` tests: held at 1.304, above the 1.2 asked for; no warning at 1.1; no cycle.
   - `flash_tests.rs`: the weights cover far less than a quarter of the picture.
   - `wall_tests.rs`: `no_look_jumps_where_its_loop_comes_round` (smooth at 12 and 20 s), 256 square.
   - `generator/mod.rs`: deterministic, animates, tint and alpha through `Canvas::paint`, sizes, cost
     (a few thousand pixels touched a frame), quiet equals no music.
   - `helpers_tests.rs`: the dial's default, 0.5, is 12 weights, which is what no dial draws.
   - `parity_all_content.rs`: needs over 20 lit pixels of a 64x36 render at time 0, when all the
     strings lie on one line. The numpy stand-in gave 26 (43 if drawn square): enough, not by much.
   - `generator/looks.rs`: drawn by `library::render`, which `crew5/base` now counts there.
   - The app's `looks_tests.rs` has no loop over every look; the new test there covers this one.

## To check by hand in the app

- Design, Library, Looks: the tile *Pendulum wave* reads at its small size (the short weights are
  about a pixel across there).
- Put it on a surface: *Start again* is offered; Animation speed over 1.3 shows the warning in plain
  words and the weights go no faster.
- The dial, *Weights (6 to 18)*, adds and takes away weights at once.
- *Move with the music* on with a song: the weights ring as they pass the middle, gently.

## To check on the real rig

- From across the room: are the strings (0.14) visible, and the smallest weights big enough?
- A door, a square and a wide shelf: the strings really seem to hang from the top edge.
- Watch for the half-minute line; at 10 and 15 s it stands in three and two straight strands.

## Least sure of

- Weights are 5 % of the short side only where there is room. On a square the shortest are about
  2 %: true lengths put them that close together, and bigger ones would share places and break
  the flash argument.
- The rate in `flashing.rs` is a stricter reading (any one second, any place) than that file's own
  (a quarter of the picture). It makes the warning say "2.3 times a second" per unit of speed. If the
  lead prefers the looser rule, delete the arm and the held-speed test.
- The to-do does not say what 18 weights should do. A 30 s round of 29 swings would need the hold at
  speed 1.03, below what the tests in `flashing.rs` ask of every kind. See *Second reading*.
- `HEARD` is 0.06 because a kind with a rate over 1 is told the music `softened` (bass at most
  0.075). It means quiet music rings the weights as fully as loud music.
- `no_place_brightens...` draws 720 pictures of 96x96 and the drag test 240 of 192x192: about a second is hoped for.
- Compiler doubts: the `f64 as u32..right` range in `hang`; closures passed as `fn(&[u8]) -> bool` in
  the shapes test; `g.size` set from a grandchild module (private field, should be visible).
- 8 ms at 960x540 is not measured.

## Left on the to-do

- **The names on screen**, in files that are not this writer's: a term `Pendulum wave` in
  `docs/terms.json` (as *Tetris* has) and a line `Weights (6 to 18)` in `docs/ordinary-names.txt`,
  each in its place. `cargo xtask check-site-docs` refuses a name that is in neither.
- **The meeting on a beat.** `GeneratorKind::cycle` with *Keep the song's beat* looks like the way, and
  is not safe yet: `SongLock` slides a lit look onto the beat within one beat, up to half a cycle.
  For a 30 s round that is 15 s of swinging in half a second. It needs a slide with a speed limit.
- The counts and words in README, the docs and the site, the changelog, the try-out card, and the
  frame time.

## Lines other crews must add

`cargo xtask check-site-docs` (`xtask/src/site_docs/names.rs`) reads every string in
`crates/lumap-core/src/looks.rs` and `project/generators.rs` that is written like a name (a capital
first, at most seven words). Both the look's name and the dial's label are, so the check fails
until these are in:

1. `docs/terms.json`, one line after *Kinetic moire*:

   ```
     {"name": "Pendulum wave", "also": [], "how": "N", "goes_to": "design/looks.md#edges-walls-nature-and-the-rest", "group": "Looks", "says": "A look. Twelve weights that swing out of step into waves and line up again. The real experiment, for a frame or under a shelf."},
   ```

2. `docs/ordinary-names.txt`, between `Weekday` and `Welcome home`:

   ```
   Weights (6 to 18)
   ```

3. `docs/design/looks.md`, in the table after *Kinetic moire*. A term must be used on a page besides
   the glossary, so the first line alone still fails:

   ```
   | Pendulum wave | Twelve weights that swing out of step into waves and line up again | A frame, a door, under a shelf |
   ```

Then `cargo xtask docs` makes `docs/reference/glossary.md` and the site again.

## Line for the looks page

**Pendulum wave**: Twelve weights swing out of step into snakes and strands, and every half minute they all line up again.

## Second reading

Read by an agent that did not write it. Nothing was built or run. The numbers come from a second
numpy stand-in, written apart from the first and not in the repository: every pixel, 60 pictures a
second, a rise being a tenth of full light, "crowded" a fourth rise of one pixel within a second.
They say something about the design and nothing about this Rust.

### Fixed

- **Dragging the dial cut the picture** (`pendulum_wave.rs`, `set` and `swing`: NEW LOGIC). Past
  twelve weights the round grew with the count, so each step of a drag moved every weight. The count
  found 14 to 90 crowded pixels in a one-second drag at speed 1, 6 to 18 or back. Now nothing about a
  weight's place depends on how many there are. The twelve make 12 to 23 swings in 30 s; each past the
  twelfth hangs in a wide gap between the long ones and makes 12.5, 13.5 ... 17.5. One more weight
  leaves all others where they are. The count finds none, up, down, or back and forth once a second.
  What it changes to look at: with more than twelve, at the half minute the extra ones stand in a
  line opposite the twelve, and all meet every minute. Twelve or fewer swing as before.
- **`dial_sets_its_length` is NOT used for this look**, though the lead asked for it. Tried on the
  writer's drawing it made a drag of the slider worse: 378 to 424 crowded pixels. The slider moves in
  whole weights, about twelve steps a second; between two steps the small weights swing off their
  places at the line, and each restart puts them back, a rise every step. It is only calm when the
  dial moves on every picture. With the change above the dial sets a count and no length of time.
- **Music alone could be a rise** (`RESTING` 0.85 to 0.9). It is under the measure now and was not:
  0.138 of full light on an amber weight, 0.095 to 0.098 now. It can step: `bar_energy` jumps at a bar
  of a listened song, and the pulse drops to QUIET at once in silence. That is no rise any more.
- `flashing.rs`: the arm's comment said less than the truth. By that file's own definition (a quarter
  of the picture) this look never flashes; the comment now says it is held by the count for one place.
- Tests: the speed and the dial now go in as OSC, MIDI, the phone and a cue send them
  (`Project::apply_patch` at `/source/look/speed`, then `FrameSource::configure` on a look that is
  already running). New: the drag, the weights that stay put with arcs apart, music alone. The
  pictures counted are 96x96 instead of 160x160; at that size the count still finds over 2000 crowded
  pixels at 2.5 times the speed, so it can tell.

### The hold

The arithmetic is right. A place is passed at two moments a swing, so its first and fourth rise lie a
whole swing and a bit apart, however uneven the two gaps are. At speed 3 / 2.3 = 1.304 the fastest
swing is 1.000 s, so the fourth always comes after more than a second. The margin is thin and real:
it is the shorter gap. Six weights (17 swings) are well under it; every count from twelve to eighteen
has the same fastest weight. The count: none at 6, 12, 13 and 18 weights at 1.304, with loud music.

One place has one weight: each weight fills at most 0.42 of the gap to its nearest neighbour's arc.

The hold is on every path: `GeneratorSource::new`, `configure` and a changed pattern all go through
`safe_speed`, and the inspector, OSC, MIDI, the phone, a cue and the lab only change the project's
speed, which arrives there. The show file keeps the speed that was set; the inspector and
`validate` say it is held. The small pictures in the editor are drawn at the look's own speed, 1.
Being a kind with a rate over 1, the look is told the music softly.

The arm stays: safe by drawing alone would need weights at half brightness (a fifth of the light),
and the bright weights are the look. **This change touches the shared flash table.**

### The four checks

1. **Flash**: at most three rises a second in any place at any speed, by the hold above; music alone
   and strings (0.14, about 2 % of light) are under a tenth; a dial drag adds none by count.
2. **White**: every weight is a colour; the brightest pixels have a part under 130 of 255 and over
   85 % is black (the count's lowest: 91 % with twelve, 88 % with eighteen on a tall door). Asserted.
3. **Easing**: a round comes back to the same picture, no seam. Weights neither appear nor leave in a
   run. *Start again* and a new weight on the dial are cuts of small lights, one each time.
4. **Loops**: read against every looping test. `parity_all_content` draws 64x36 of a 341x192 picture
   at time 0: recounted 25 pixels over the 20 asked for (23 a moment later). A brighter string gives
   26 at best, so nothing was changed for it: it is the string's 24 rows that count.

### What a build is most likely to reject

- `set`: the closure taking `(i, &own): (usize, &f64)`.
- `at as u32..right` in `hang` parses as `(at as u32)..right`. The closures given as `fn(&[u8]) -> bool`
  capture nothing. `g.size` is private to `generator`, and this test module is inside it. All fine by reading.

### Left open

- *Start again* or the dial moved back and forth three times a second or faster can light a small
  place more than three times a second (17 pixels of 16384 by the count). No hold here covers a hand.
- How eighteen look in this new way has been seen by nobody.

Verdict: ready for the proving lane, after the third reading of `set`, `swing` and the three new tests.

## Third reading

Read by a third agent. Nothing was built or run. The numbers come from a C stand-in written from the
Rust line by line (bytes and dither included), not in the repository: every pixel, a rise being a
tenth of full light, "crowded" a fourth rise of one pixel within a second.

### Found and fixed (new logic, about 25 lines, in `set`)

- **A dial drag still made fourth rises.** The second reading found none, but had not tried enough
  moments. One sweep from 6 to 18 or back in a second, at the held speed, from 24 moments of the round,
  192x192: 6 to 8 of the 24 had some, 7 pixels of 36864 at worst (22 of 65536 at 256x256). Far from
  a flash of the picture, but against the rule for one place. The cause was a weight's *size*, which
  still depended on its neighbours: it shrank when a new one came beside it and grew when that left.
- Now a size does not depend on the count. The twelve keep the size they had, so the look as it comes
  draws the same picture. A weight past the twelfth fills at most `ROOM` (0.8) of what the
  twelve leave free. **What it changes to look at:** the extra ones are smaller the shorter they
  hang, from 0.025 to 0.004 of the short side (the last is about a pixel from middle to edge at
  256x256); it was 0.025 to 0.010. Under twelve, the shortest is a little smaller than before.
- The same sweeps again: none, at speed 1.304, 1 and 0.3, up, down, and there and back. None either
  at twenty steps a second back and forth without a rest, or with music stepping at random on every picture.
- Tests: the one for one weight more now compares sizes too (it fails on the old `set`). The drag
  test had started at a moment and size where the old drawing passed; it now starts at 90.5 s on
  192x192, where the stand-in counted 6 with the old sizes and 0 now.

### Checked and left

- **The hold.** The fastest weight makes 23 swings in 30 s at every count from twelve; the extras stop
  at 17.5. 3 / (3 x 23/30) = 1.304, so one swing a second. No crowded pixel over 62 s of the round
  (the meeting at 60 included) with 6, 7, 11, 12, 13, 15 and 18 weights and loud music; at 30, 60 and 144
  pictures a second; from 32x32 to 724x90, 512x128 and 128x512; with music stepping 4 and 8 times a
  second and at random on every picture, at speeds 0.1, 0.3, 1 and 1.304.
- **Why an arm and not a safe drawing.** How often a place is passed is the speed itself. Only weights
  under a tenth of full light could go faster, and the bright weights are the look. `flashing.rs` says so.
- **The seam.** `cycle` is `None` for this look, so nothing wraps it at 30 s and no beat lock moves it.
  `swing` wraps at 60 s, where 12.5 to 17.5 swings in 30 s are whole numbers: 25 to 35.
- **As a compiler.** The closure the second reading doubted is gone; no index or borrow of the list
  is left in it. The rest agrees with `Canvas`, `Dial::value`, `apply_patch`, `source`, `configure` and
  `frame` as declared. The pinned counts (64 kinds, 60 looks, the list of dials) agree.
- **Tests.** The speed test can tell: 2125 crowded at 2.5 times the speed in the stand-in, over 10000
  rises where it asks for 1000.

### Still open

- Nobody has seen thirteen to eighteen weights, and the smallest extras may be hard to see on a wall.
- *Start again* by hand several times a second is held by nothing, as the second reading says.
- `set` was changed again here, so its last lines have been read by nobody but their author.

Verdict: ready for the proving lane by reading and by count, once someone has read the new lines of `set`.

## Last reading

Verdict: **READY for the proving lane.** Read by a fourth agent, who changed no code and no test. Nothing
was built or run in Rust; the numbers come from a small numpy copy, not in the repository.

- **As a compiler.** The new lines of `set` agree with their types (all `f64`, the count `usize`),
  borrow nothing that outlives them, and trip no lint the workspace leaves on: the casts are allowed
  in `Cargo.toml`. `rustfmt --check` is clean.
- **A weight does not depend on the count.** `whole` and `room` read only the longest string and the
  weight's own swings, never the list. The copy of `set`, for every count from 6 to 18 at six string
  lengths (0.945 for a square and anything wider, up to 3.945 for 1:4): string, swings and size
  are equal at every count. The tint is not: see below.
- **Room.** No size is zero or negative and no arc touches another. The closest two are 0.001 of the short
  side apart (square, 17 to 18 swings), which is less than a pixel, so both can light one pixel's edge.
  That is no extra rise: such a pixel is at most half covered by one of the two at a time, under a tenth of
  full light. Every weight keeps `MARGIN` from the sides and the bottom at every shape.
- **The smallest weight** (17.5 swings) is 0.004 on a square and wider, 0.020 on 1:2 and 0.025 on 1:4. On
  64x64 it is under a pixel: its brightest pixel has a quarter of its light on average and at times almost
  none. No test draws more than twelve that small. Those that do draw more: the dial test at 256x256 (2860,
  3503 and 4953 lit pixels with 6, 12 and 18; every line assert holds), the speed test at 96x96 (13403
  rises, none crowded) and the drag test at 192x192.
- **The two changed tests.** The one for one weight more fails on the old `set` by reading (the weight of 17
  swings shrinks when the one of 17.5 comes) and passes on the new. The drag test: 6 crowded with the
  old `set`, 0 of 45692 with the new, and 0 from five other moments. No assert was loosened.

### Still open

- Thirteen to eighteen weights have never been seen by anybody, in the app or on a wall, and the smallest
  extras may be hard to see.
- Under twelve weights the tints move with the count, more than the comment's "a little": 6 to 12 at once
  changes one weight's light by up to 0.16 of full light, one step by 0.06 at most. A drag adds no fourth
  rise by the counts above. OSC or a hand throwing the dial from end to end more than three times a second
  is held by nothing, as the second reading says.
