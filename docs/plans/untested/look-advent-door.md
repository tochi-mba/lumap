# Advent door (look-advent-door)

Written 2026-12-22, not built or run. No cargo command was used. The drawing's sums were copied
by hand into a throwaway Python script (not in the repository) to look at the picture and try the
tests' numbers; that copy is not the Rust, so it proves nothing about the Rust.

## Files changed

- `crates/lumap-sources/src/generator/library/advent_door.rs` (new): the drawing.
- `crates/lumap-sources/src/generator/library/advent_door_tests.rs` (new): its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line, an arm in `render` and one in
  `render_told` (which takes both the dial and the hour, so `render_dialled` needs none).
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::AdventDoor`. A file names it
  `advent_door`; no old file can hold it, so `SCHEMA_VERSION` stays.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Seasonal, label, dial,
  `has_beginning`, `knows_the_hour`.
- `crates/lumap-core/src/looks.rs`: one `Look`, at the end of the seasonal group.
- `crates/lumap-core/src/looks_tests.rs` (60 looks), `project/tests.rs` (64 kinds, the seasonal
  list), `project/dial_tests.rs` (the list of dials, one new test).
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-advent-door-any-date.md` (new): the part not done here.

## Tests written

`cargo nextest run -p lumap-sources generator::library::advent_door`:
- `as_many_are_open_as_days_have_come`: 1, 15 and 24 open on those days, none outside, on a door,
  a wide front and a square, read from the picture through `render_tuned`.
- `every_shutter_has_its_own_number_big_enough_to_read`: the layout for four shapes, strokes of
  three pixels or more, a number on every shutter.
- `it_draws_at_any_shape_the_same_each_time_with_black_between_and_no_white`: size, determinism,
  nothing over 235 of 255, mean under 120, black between and round the shutters.
- `no_place_gets_brighter_more_than_twice_a_second`: every pixel, speeds 1, 4 and 10, silent, with
  a song of 210 beats a minute and with a pulse that jumps every other picture, started at each
  stage of the hour striking.
- `no_music_makes_the_open_scenes_flash`: held still, neither of those makes one counted rise.
- `dragging_the_lamp_from_end_to_end_does_not_flash`
- `nothing_cuts_at_the_hour_or_at_midnight`
- `it_comes_up_softly_and_the_open_scenes_swell_on_the_beat`
- `a_size_drawn_before_is_not_worked_out_again`

`cargo nextest run -p lumap-core dial_tests looks`:
- `the_advent_door_has_a_warm_lamp_a_beginning_and_the_date`

`cargo nextest run -p lumap-app looks_tests`:
- `the_advent_door_goes_on_a_surface_and_its_settings_show_the_lamp_and_start_again`

Existing tests that loop over every look or kind, and why this one should pass:
- `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: by
  construction, without a limit in project/flashing.rs; see the second reading below.
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round` (12 s and 20 s: only slow breathing)
  and the last check of `a_scene_from_a_tall_photograph_is_drawn_tall` (256 by 256).
- `generator/mod.rs`: deterministic, animates (1.25 s against 2.3 s: still coming up at the
  first), tint and alpha, any shape, silence, cost.
- `helpers_tests.rs`: told nothing, and the dial at its default.
- `generator/looks.rs` and `illusions.rs`: they count the looks in `library/`.
- lumap-core `flashing.rs` (no rate of its own, so any speed), `looks_tests.rs`,
  `occasions_tests.rs` (the blurb says no occasion's word), `project/tests.rs`, `dial_tests.rs`.
- `parity_all_content.rs`: it draws at 0 s, which is why the look starts at 6 % and not black.

## Line for the looks page

Advent door: twenty-four numbered shutters, and one more stands open on a small lamplit scene
every day of December, today's knocking from the inside before it opens.

## Lines the lane must add

- Glossary (`docs/terms.json`): "Advent door", "A look: twenty-four numbered shutters, one more of
  them open every day from 1 to 24 December."
- Dial label for the names list: "Lamp warmth".
- (Done in the second reading: "Advent door" is in the christmas list of
  `crates/lumap-core/src/looks/occasions.rs`.)
- CHANGELOG: "New look: Advent door".
- The counts (59 to 60 looks, 63 to 64 kinds) and the generated docs.

## To check by hand in the app

- The tile in Design, Library: 24 shutters at 88 by 46 points. The digits are only just readable
  there; the to-do hoped for four or six shutters on the tile.
- Lamp warmth, dragged end to end: the light goes from cool to amber with no jump.
- Start again: the picture cuts down to nearly dark and comes up with today's shutter shut; two
  knocks leave it ajar, then it opens.
- Set the clock to 23:59:50 on 30 November, 14, 24 and 25 December and watch midnight.

## To check on the real rig

- Read every number from the sofa on the real door.
- Whether the knocks are seen: each leaves one corner of the shutter ajar by an eighth of its width.
- Whether the scenes are bright enough beside the painted shutters.
- Frame time in a release build (the to-do's 600 frames at 960x540); nothing was measured.

## Least sure of

- Nothing here was compiled. Likeliest complaints: type inference of the `from_fn` arrays in
  `draw`, and pedantic clippy on the scene functions.
- `SHEETS` is a process-wide list of the last four sizes. More than four sizes drawn at once would
  work a sheet out every frame. The lock is held while a sheet is made.
- The knock is a gap that jumps ajar with light in it and stays. The shutter's face does not
  shake, because moving strokes would brighten places again and again.
- A held hour (an hour held on the wall for a photograph) exactly on the hour draws today's
  shutter open; one held within eight seconds after the hour would draw it shut.
- At speed 0 from its first frame it stays at 6 % brightness with today's shutter shut.
- UI test: `Lamp warmth` and `Start again` are looked for with `query_all_by_label`, as
  `content_tests.rs` does for `Animation speed`.

## Left on the to-do

- Counting to another date: `todo/look-advent-door-any-date.md`. With it goes the UI test that
  types a bad date.
- A shutter tint of its own: the look's Tint colours everything, lamp and shutters alike.
- More than eight scenes; they come round three times in other colours.
- The look at a render through `lumap render`, the frame times, and the docs line and changelog.
- The lead's note asks which surfaces this look owns at Christmas: one door or cupboard front.

## Second reading

By an agent that did not write it, on 2026-12-22. Read, not built or run. The whole diff was read
as a compiler and as an engineer, with every test that loops over the looks or the kinds.

What was wrong, and is changed (new logic, so a third agent should read it):

- `advent_door.rs`, `knock`, `at_the_start`, `on_the_hour`, `shutters`: a place at today's edge
  brightened three times in a second at speed 10 (picture up, knock, opening). The look is not told
  its speed, so real-time gaps cannot be drawn. Instead what brightens never goes back: a knock
  leaves the shutter ajar, and the opening takes over from there (`draw`, the larger of the two and
  not their sum).
- `swell` replaces `beat`: breath and beat are mixed into one range of 6 % of the scenes' light.
  Before, the beat took 30 % away between beats, and a song over 180 beats a minute passed three
  rises a second. Tomorrow's lamp no longer hears the music and flickers once in 18 seconds.
- `FIRST` is 0.06, not 0.35: starting again cuts down, never up. `parity_all_content.rs` needs 20
  pixels with a part over 4 of 255; the numbers are 14 there.
- `Shutter::glow`: found with a copy in Python. Started in the second after an hour strikes, at
  speed 10, today's shutter opened, shut and lit up again: three. The glow now comes with the first
  knock and not as the hour shuts the shutter.
- `kept_in` split from `sheet`, so the test of the kept sizes can prove that one is reused; it could
  not fail before.
- Tests: at most two rises where three were allowed, at 210 beats a minute and with a nonsense
  pulse. The brightest pixel at 0 s is now asked to be 8 of 255 or more, not 60, since it starts dim.
- `occasions.rs`: "Advent door" is found by christmas.

The four checks:

1. FLASH: at most two rises of 12 of 255 in any second, for any one pixel. Ways to rise: the picture
   coming up; then today's shutter uncovering a place, once. The breath and the music together move
   a pixel by at most 0.06 x 0.6 x 255 = 9 (mean of its colours), under what is counted and under a
   tenth of full light, whatever the pulse. A throwaway copy in Python (60 by 120, every pixel;
   plain blocks for the numbers, and the palest and a dark plain colour for the scenes) gave 2 at
   the most: speeds 1, 4 and 10, silent and with a pulse that jumps every other picture, started
   every quarter second from just before an hour to nine seconds after; also across midnight, and at
   60 pictures a second. With the music alone it counted none. The copy is not the Rust.
2. WHITE: no part of a pixel over 0.92 (235 of 255), black between and round the shutters, asserted.
3. EASING: comes up from 6 % over 1.5 s of the look. The hour shuts one shutter over 3 s; midnight
   changes over 8 s. There is no loop.
4. LOOPS: every test over all looks or kinds was read against it; none should fail.

The hour: only today's shutter answers it. Told late, held or put back, that one shutter cuts once.
On the 25th all of them swing shut over eight seconds; were the hour told late there, they would cut
shut once, which is a fall. A wrong date put right changes many shutters in one picture, once.

The kept sheets: four at most, about 2.4 MB each at the size a look is drawn, behind one lock that
a panic cannot jam. More than four sizes on show at once would draw right but slowly.

Risks left:

- Start again pressed three times in a second, at a speed near 10, is three or more rises: the
  look comes up in 0.15 s there. Nothing in this file can see that; the output limiter can.
- The beat is now gentle (the picture's light changes by about 2.6 %). The test asks for 2 %; the
  copy gave 2.6 % with an average scene, so that number is the likeliest to need a look.
- A look put on a wall runs from the show's clock, as every look does: it knocks and opens after
  Start again, on the hour, and at the start of a show.
- What a build is most likely to reject: a pedantic lint in the scene functions, or the closure in
  the list of songs in the flash test.

Verdict: not to be merged until a third agent has read the new logic; then ready for the proving lane.

## Third reading

By an agent that wrote neither part, on 2026-12-22. Read, not built or run. Compiled by eye
against `render_told`, `Tuning`, `Canvas`, `AudioPulse`, `ShowHour`, the sheet cache and the test
helpers: nothing found that a build should reject.

The sums were made again from the Rust in a throwaway C copy (the real scenes, digits, dither and
rounding to bytes, 60 by 120, every pixel, 30 pictures a second and 60 at speed 10). The copy is not
the Rust. Rises were counted three ways: 12 of 255 in the mean of the colours (the repository's own
test), a tenth in that mean, and a tenth of relative luminance (what `flash_tests.rs` measures).

| What | Worst second, 12 of 255 | A tenth, per pixel | A tenth, per place (8 by 8) |
|---|---|---|---|
| Started every quarter or half second round an hour strike, speeds 1, 4, 10 | 2 | 2 | 1 (2 at 60 pictures a second) |
| The strike while it runs, speeds 1, 4, 10 | 1 | 1 | 1 |
| Midnight into the 1st, 15th, 25th and 26th, running | 1 | 1 | 1 |
| Started in the first nine seconds after midnight | 2 | 2 | 1 |
| The hour told late, up to 2 s after the start | 3 (speed 10) | 2 | 1 |
| Music alone (210 a minute, jumping, random every picture, every other picture) | 0 | 0 | 0 |

The first row was run silent and with each of those four kinds of music; it made no difference.

- "What brightens never goes back" is so in the code within one round. `open`, `upper` and `lower` of
  the start only rise, those of the hour only rise after its three seconds of shutting, and the
  smaller of two rising things rises; `draw` takes the larger of ajar and turned. A pixel comes up,
  may lose its number or its glow, and is uncovered: two rises. The strike shuts it over 3 s of the
  clock at any speed, and its knocks and opening keep the clock too.
- The 25th shuts them all over 8 s of the clock, not of the look: speed does not shorten it.
- The dial: dragged end to end the relative luminance of a pixel moves by 0.076 at the most, and by
  0.007 in one of 20 steps, so it is never a counted rise. The plain mean of the colours moves by up
  to 0.127 in tomorrow's gap (blue against amber): thrown from end to end many times a second it is
  a change of colour there, and no rise of a tenth of luminance even with a jumping pulse.
- The lowered limit at 0 s only says the first frame is not blank: the brightest part is 14 or 15 of
  255 at every size tested. `parity_all_content` wants more than 20 pixels over 4: at 64 by 36 the
  copy has about 940 to 1140 of the surface's 1620, on any date.
- The beat: with the real scenes the picture's light changes by 3.4 %, not 2.6 %, against the 2 %
  the test asks for. The margin is fair, so neither the look nor the test was changed. Music moves a
  pixel by at most 10 of 255 on an open scene; in a lit gap (the peep outside December, the 25th as
  it shuts) by 13 of 255, 0.083 of relative luminance: under a tenth.

Changed:

- `advent_door.rs`, `shutters`: at midnight into 1 December the first shutter lit a crack at once, as
  if it had stood ajar the day before. It stays shut now. `nothing_cuts_at_the_hour_or_at_midnight`
  asks for it: the most a pixel may brighten there is 40 of 255 (100 before, 19 now in the copy: the
  soft last pixel of each shut shutter's free edge is a little lighter outside December).
- The comment on `SWELL` said under a twentieth of full light; that is not so in a lit gap.

Not settled here: Start again pressed three times in a second at a speed near 10 is still three or
more rises. It is written up as the to-do `start-again-is-never-a-flash`, on another branch.

Verdict: ready for the proving lane.
