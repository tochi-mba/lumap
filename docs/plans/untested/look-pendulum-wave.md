# Pendulum wave

Written, not built or run. No Rust here has been compiled. The same formulas were tried in a small
throwaway numpy script (not in the repository): the pictures at 0, 2, 5, 7.5, 10 and 15 s looked
as meant, and the count of brightenings below came from it. That says something about the design
and nothing about this code.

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
- More than twelve weights make a round longer than 30 s (38 s for eighteen), so that the shortest
  never swings faster than the speed is held for. The to-do does not say what 18 should do. The
  other way, a 30 s round of 29 swings, would need the hold at speed 1.03, below what `flashing.rs`
  tests ask of every kind.
- `HEARD` is 0.06 because a kind with a rate over 1 is told the music `softened` (bass at most
  0.075). It means quiet music rings the weights as fully as loud music.
- `no_place_brightens...` draws 720 pictures of 160x160 in a debug build: perhaps a few seconds.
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

## Line for the looks page

**Pendulum wave**: Twelve weights swing out of step into snakes and strands, and every half minute they all line up again.
