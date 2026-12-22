# Midnight over the shelf

Written 2026-12-22 by reading. Not built, not run, not measured. The only thing that ran is a
separate copy of the drawing's arithmetic in Python (not in the repository), used to look at a few
frames and to choose the tests' limits. It is not proof of the Rust.

Changed by its second reading (see the end): wired to the dial and the hour in
`generator/library/mod.rs`, and no longer held on the beat of a song.

## Files changed

- `crates/lumap-sources/src/generator/library/midnight_over_the_shelf.rs`: new, the drawing.
- `crates/lumap-sources/src/generator/library/midnight_over_the_shelf_tests.rs`: new, its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arms in `render` and `render_told`.
- `crates/lumap-core/src/project/source_types.rs`: the variant.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Seasonal, label, dial,
  `dial_sets_its_length` and `knows_the_hour`.
- `crates/lumap-core/src/project/flashing.rs`: its rate, 2 a second, which holds it to speed 1.5.
- `crates/lumap-core/src/looks.rs`: the look, after Frost crystal.
- `crates/lumap-core/src/looks_tests.rs`, `project/tests.rs`, `project/dial_tests.rs`: the lists and
  counts that name every look, and one new test of the dial.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

The project format does not change: a new `GeneratorKind` value that no old file holds, so
`SCHEMA_VERSION` stays 2. An older lumap cannot read a show that uses the look, as with every look
added before.

## Tests written

`cargo nextest run -p lumap-sources generator::library::midnight_over_the_shelf` runs:

- `at_twelve_twelve_rockets_go_up`: counts them in the pictures, the clock running from 12:00.
- `the_source_the_show_runs_draws_for_its_dial_and_the_hour`
- `it_strikes_the_hour_as_a_clock_does`
- `from_eleven_they_come_faster_every_ten_minutes_until_the_finale`
- `the_pace_changes_only_while_its_rockets_are_dark`
- `no_two_bursts_start_within_a_second`
- `a_clock_put_forward_or_back_an_hour_fires_no_volley`
- `no_song_brings_the_bursts_closer_together`
- `dragging_the_dial_end_to_end_in_a_second_flashes_nothing`
- `it_starts_dim_and_comes_up_softly`
- `a_wash_comes_up_softly_and_is_never_over_a_quarter_of_full_light`
- `no_place_on_the_wall_brightens_more_than_three_times_a_second_in_the_finale`
- `nothing_is_pure_white_and_most_of_the_wall_stays_dark`
- `it_is_drawn_on_any_shape_the_same_each_time_and_ends_in_black`
- `a_clock_held_on_the_hour_still_has_its_steady_rockets`
- `the_song_brightens_the_sparks`

`cargo nextest run -p lumap-core dial_tests looks project::tests flashing` runs the changed lists and
`the_rockets_come_every_eight_seconds_until_somebody_says_otherwise`.

`cargo nextest run -p lumap-app the_midnight_rockets_go_on_a_surface_and_show_the_seconds_between_them`
finds the tile, puts it on a surface, finds the dial and takes it off with one undo.

The four safety rules, by how it is drawn:

1. **At most three rises a second**, 2. **never white** and 3. **eased**: see "Second reading".
4. **The tests that go over every look**, read and expected to pass:
   - `looks_tests.rs`: unique name, has a look, label is the look's name, letters and dashes in the
     id, in the list of looks that move with the music, count 60.
   - `dial_tests.rs`, `project/tests.rs`: lists and counts changed to hold it.
   - `flashing.rs`: held at 1.5, over the 1.2 asked for; it has no cycle.
   - `flash_tests.rs`: at speed 10 it runs at 1.5, one burst in 5.3 seconds at the default dial.
     That test does not try the dial or the finale: the tests here do.
   - `wall_tests.rs`: at 12 and 20 seconds, where jumps are looked for, the wall is dark.
     `native_size` is the usual square.
   - `generator/mod.rs`: the same each time, different at 1.25 and 2.3 seconds (a burst, then dark),
     tint and alpha kept, any shape, silence is the plain picture. The cost test compares it with the
     other looks and is the one to watch.
   - `helpers_tests.rs`: told nothing, and at the default dial, it is the plain picture. Both hold
     through the arm in `render_told`.
   - `parity_all_content.rs`: drawn just after time nought, when a burst is half a second old at a tenth
     of its light: dim, and by the Python copy 130 of 2304 pixels are over the test's 4 of 255 (it asks for 20).

## To check by hand in the app

- Library, Looks: the tile shows bursts at 96 pixels and has the music badge.
- Its settings show "Seconds between rockets (2 to 60)" and no Start again; at 2 they come faster.
- With the computer's clock set just before an hour, count the rockets. Then 23:09 to 23:12, and
  23:59 to 00:03: the wall goes quiet for a few seconds at each change and carries on.
- With a song playing the rockets come as without one; only the sparks brighten a little.
- Drag the seconds between rockets quickly: the wall goes dim until the drag ends.
- `lumap render` at door, shelf and square shapes, and three renders of one burst.

## To check on the real rig

- The wash is seen on the wall but does not light the room up, also in the finale.
- Sparks are not lost at the distance people sit, and colours can be told apart.
- A person who dislikes flicker is asked how the finale feels.
- Frame time in a release build at 960x540: 600 frames, in the finale with the dial at 2.

## Least sure of

- Everything about compiling. Most likely to be refused: the closures in the tests.
- A clock held still. The to-do asks for twelve launches with the clock held at 12:00. A held clock
  never moves on, and a look is told only the time, not that it is held. Here a held clock strikes
  nothing, and exactly on the hour it keeps the steady rockets. The test runs the clock from 12:00.
  Held within about twenty seconds after an hour, the wall can be dark or show rockets hanging still.
- The strike is not on the beat and does not follow the speed: it goes by the clock.
- The first rocket of the strike goes up three seconds after the hour.
- The rate of 2 in `flashing.rs` is reasoned, not measured. It also makes the settings warn over speed 1.5
  that the look would flash; at the default dial it would not.
- Clocks that jump (summer time, a clock set by hand) cut from one moment to another.
- Its small round light is like `Canvas::light`, but in colour; `hearth.rs` has the same code inside
  its own loop. A shared one would belong in `canvas.rs`.
- `lumap-session/src/assistant_tools.rs` matches words of a request to blurbs: "wall" and "light" are
  in this one. Later looks lose ties, so no test should change, but none was run.

## Left on the to-do

- "The burst, not the launch, is on the beat": not done, on purpose (see "Second reading"). It needs
  a way to be told the next beats without the look's clock being cut, and the same spacing.
- The app test that counts twelve launches with the clock held (see above).
- The renders, the frame times and the minute with Wall Sim.
- The words: `docs/design/looks.md`, `docs/terms.json` and the glossary, the guide's line that midnight
  goes by the computer's clock, the counts of looks and patterns in the README, docs and site,
  and `CHANGELOG.md`.

## Line for the looks page

Midnight over the shelf: rockets go up and light the wall round them, as many as the clock strikes on
the hour, faster and faster from eleven, with a two minute finale at midnight.

## Second reading

Read 2026-12-22 as a compiler and as an engineer. Nothing was built or run. The numbers below come from
a Python copy of the new arithmetic, which is not proof of the Rust.

**What was wrong.** The look was held on the song's beats (`cycle`, eight seconds in sixteen beats).
`song_lock.rs` slides a look as much as half a cycle within one beat: 4 seconds of the look's clock in
0.29 s at 210 beats a minute (the most `audio/listen.rs` reports), four or five bursts of the finale. A song
that starts or jumps also cuts to other rockets, and overrides starting again when the dial moves.
Moving the dial laid every rocket out anew at each step.

**What was changed** (all of it new logic of the second reader; a third agent should read it):
- `project/generators.rs`: no `cycle`, so no song reaches the look's clock; `dial_sets_its_length`.
- `library/midnight_over_the_shelf.rs`: the finale goes by the hour's seconds (`Pace::finale`,
  `FINALE_TRAIN`, `in_the_air`); `HURRY_CLOSEST` 1.5 to 2; `WASH_RISE` 0.3 to 0.5, `WASH_FADES` from 0.6;
  the look's clock starts at a tenth of its light and comes up over two seconds (`FIRST_LIGHT`,
  `WARM_UP`, `HEAD_START` 1 to 0.5); `light` is `pub(super)`.
- `library/mod.rs`: the arm in `render_told`, with the quiet pulse as `render_live` hands it.
- Tests: spacing, a changed clock, a song at 210 and 360 starting, jumping and ending in the finale, the
  dial dragged end to end in a second through `FrameSource::configure`, the dim start, the white assert.

**The cost.** The to-do asks for the burst on the beat; it is no longer. The song only brightens the sparks.
If the owner wants it back it needs the spacing kept, not `cycle`.

1. FLASH. (a) Steady: two seconds of a clock held to 1.5 is 1.33 s apart, 0.75 bursts a second.
   (b) Strike: 1.5 s of the real clock, with the steady ones faded out. (c) Finale: 1 s of the real
   clock, whatever the speed. (d) A song changes none of these, at any tempo. (e) A dial that moves
   starts the look again, dim. No two bursts start within a second in any of them. In the copy the most a
   place (a 64th of the picture) rises by a tenth is once a second in the finale and in a drag;
   for places a sixteenth across, twice. A wash takes 0.33 s to come up at the fastest.
   **Not covered by that count:** a single pixel under passing sparks can change by a tenth up to
   seven times a second (about one pixel in a hundred, each at its own time). At most 4 % of the
   picture is over a tenth of full luminance at once, so no flash of a quarter of it is possible,
   and `flashing.rs` does not count such small lights as one.
2. WHITE. Pixels stop at 0.9, a wash at 0.25. Near white (all three over 200 of 255) is 0.4 % of the picture
   at most in the copy; the test allows 1 %.
3. EASING. Rockets, washes and sparks fade; pace changes in the dark; no loop. The exceptions are cuts by a
   person: a dial moved (to a dim picture), or a clock set by hand into a strike or the finale (one cut to at
   most four lit bursts, once). Summer time lands on a whole hour and strikes it from its first rocket.
4. LOOPS. Read against `looks_tests`, `dial_tests`, `project/tests`, `flashing`, `flash_tests`, `wall_tests`,
   `generator/mod.rs`, `helpers_tests`, `looks.rs`, `parity_all_content`: dark at 12 and 20 s, not blank at nought.

**Left as risks.** An hour held on the wall from the lab, swept through 23:00 to 24:00, cuts at each of six
paces. A clock held in the finale shows still rockets. Speed 0 holds the frame, the strike with it.

**A build is most likely to reject:** closures and inferred numbers in the tests, a pedantic lint in them.

Verdict: ready for the proving lane, after a third agent has read the new logic.
