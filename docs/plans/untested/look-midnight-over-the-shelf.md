# Midnight over the shelf

Written 2026-12-22 by reading. Not built, not run, not measured. The only thing that ran is a
separate copy of the drawing's arithmetic in Python (not in the repository), used to look at a few
frames and to choose the tests' limits. It is not proof of the Rust.

**Not wired to the dial and the hour yet.** The look needs an arm in
`crates/lumap-sources/src/generator/helpers.rs`, which this crew's writers were told not to edit.
Until the two edits below are made, the look only sends up a rocket every eight seconds: its dial
does nothing, it does not strike and it has no midnight. The test
`the_source_the_show_runs_draws_for_its_dial_and_the_hour` fails until then, on purpose. Do not
merge the look without them.

1. In `crates/lumap-sources/src/generator/library/mod.rs`, `mod midnight_over_the_shelf;` becomes
   `pub(super) mod midnight_over_the_shelf;`.
2. In `crates/lumap-sources/src/generator/helpers.rs`, add `library` to the `use super::{...}` line,
   and this arm to `render_tuned`, before the `_` arm:

```rust
(GeneratorKind::MidnightOverTheShelf, Tuning { dial, hour })
    if dial.is_some() || hour.is_some() =>
{
    // As `render_live` hands it the music: nothing at all while nothing plays.
    let pulse = pulse.clamped();
    let pulse = if pulse.is_quiet() {
        AudioPulse::QUIET
    } else {
        pulse
    };
    let c = Canvas::new(width, height);
    library::midnight_over_the_shelf::light(t, c, color, pulse, dial, hour)
}
```

## Files changed

- `crates/lumap-sources/src/generator/library/midnight_over_the_shelf.rs`: new, the drawing.
- `crates/lumap-sources/src/generator/library/midnight_over_the_shelf_tests.rs`: new, its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: the variant.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Seasonal, label, dial,
  `knows_the_hour`, and `cycle` (eight seconds, sixteen beats).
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
- `the_source_the_show_runs_draws_for_its_dial_and_the_hour`: fails until the two edits above.
- `it_strikes_the_hour_as_a_clock_does`
- `from_eleven_they_come_faster_every_ten_minutes_until_the_finale`
- `the_pace_changes_only_while_its_rockets_are_dark`
- `never_more_than_two_bursts_start_in_any_second`
- `a_wash_comes_up_softly_and_is_never_over_a_quarter_of_full_light`
- `no_place_on_the_wall_brightens_more_than_three_times_a_second_in_the_finale`
- `nothing_is_pure_white_and_most_of_the_wall_stays_dark`
- `it_is_drawn_on_any_shape_the_same_each_time_and_ends_in_black`
- `a_clock_held_on_the_hour_still_has_its_steady_rockets`
- `the_song_brightens_the_sparks_and_the_bursts_fall_on_its_beats`

`cargo nextest run -p lumap-core dial_tests looks project::tests flashing` runs the changed lists and
`the_rockets_come_every_eight_seconds_until_somebody_says_otherwise`.

`cargo nextest run -p lumap-app the_midnight_rockets_go_on_a_surface_and_show_the_seconds_between_them`
finds the tile, puts it on a surface, finds the dial and takes it off with one undo.

The four safety rules, by how it is drawn:

1. **At most three rises a second.** The steady bursts are never closer than one second of the look's
   clock, and its rate in `flashing.rs` holds that clock to 1.5 times: at most 1.5 bursts a second by
   speed. The strike goes by the real clock, one every 1.5 seconds, while the steady ones are out.
   The beat only decides when a burst comes. The song's bass, a slow swell, brightens the sparks by
   up to 15 %, and by about 1 % as the show plays it (a look with a rate over 1 hears music softly). There is no limiter in the look.
2. **Never white.** Every pixel stops at 0.9 of full light. A wash is at most 0.25, and where washes
   overlap the brighter one counts, not the sum.
3. **Eased.** A wash rises over 0.3 seconds of the look's clock (0.2 at speed 1.5). Sparks fade in and
   out, a climbing rocket fades in at the edge, and the pace changes only while the steady rockets
   have faded out. There is no loop.
4. **The tests that go over every look**, read and expected to pass:
   - `looks_tests.rs`: unique name, has a look, label is the look's name, letters and dashes in the
     id, in the list of looks that move with the music, count 60.
   - `dial_tests.rs`, `project/tests.rs`: lists and counts changed to hold it.
   - `flashing.rs`: held at 1.5, over the 1.2 asked for; sixteen beats a cycle is exactly its fewest.
   - `flash_tests.rs`: at speed 10 it runs at 1.5, one burst in 5.3 seconds at the default dial.
     That test does not try the dial or the finale: the tests here do.
   - `wall_tests.rs`: at 12 and 20 seconds, where jumps are looked for, the wall is dark.
     `native_size` is the usual square.
   - `generator/mod.rs`: the same each time, different at 1.25 and 2.3 seconds (a burst, then dark),
     tint and alpha kept, any shape, silence is the plain picture. The cost test compares it with the
     other looks and is the one to watch.
   - `helpers_tests.rs`: told nothing, and at the default dial, it is the plain picture. Both hold
     with and without the arm above.
   - `parity_all_content.rs`: drawn just after time nought, when a burst is already one second old,
     so the picture is not blank.

## To check by hand in the app

- Library, Looks: the tile shows bursts at 96 pixels and has the music badge.
- Its settings show "Seconds between rockets (2 to 60)" and no Start again; at 2 they come faster.
- With the computer's clock set just before an hour, count the rockets. Then 23:09 to 23:12, and
  23:59 to 00:03: the wall goes quiet for a few seconds at each change and carries on.
- A song the show maker has listened to: bursts on the beat, also in the finale.
- `lumap render` at door, shelf and square shapes, and three renders of one burst.

## To check on the real rig

- The wash is seen on the wall but does not light the room up, also in the finale.
- Sparks are not lost at the distance people sit, and colours can be told apart.
- A person who dislikes flicker is asked how the finale feels.
- Frame time in a release build at 960x540: 600 frames, in the finale with the dial at 2.

## Least sure of

- Everything about compiling. Most likely to be refused: the `pub(in crate::generator)` function in a
  private module, and the closures over `chunks_exact` in the tests.
- A clock held still. The to-do asks for twelve launches with the clock held at 12:00. A held clock
  never moves on, and a look is told only the time, not that it is held. Here a held clock strikes
  nothing, and exactly on the hour it keeps the steady rockets. The test runs the clock from 12:00.
  Held within about twenty seconds after an hour, the wall can be dark or show rockets hanging still.
- The strike is not on the beat and does not follow the speed: it goes by the clock.
- The first rocket of the strike goes up three seconds after the hour.
- Very fast songs. The look's clock follows the song, so over 240 beats a minute the finale starts
  more than two bursts a second (three at 360), and a wash rises in under 0.2 seconds over 180.
- A song starting while the look is up. `song_lock.rs` slides a look onto the beat within one beat,
  up to four seconds of its clock with this cycle, so in the finale a few bursts could open close
  together, once. Each wash is still at most a quarter. Every look with a cycle slides like this.
- The rate of 2 in `flashing.rs` is reasoned, not measured. It also makes the settings warn over speed 1.5
  that the look would flash; at the default dial it would not.
- Clocks that jump (summer time, a clock set by hand) cut from one moment to another.
- Its small round light is like `Canvas::light`, but in colour; `hearth.rs` has the same code inside
  its own loop. A shared one would belong in `canvas.rs`.
- `lumap-session/src/assistant_tools.rs` matches words of a request to blurbs: "wall" and "light" are
  in this one. Later looks lose ties, so no test should change, but none was run.

## Left on the to-do

- The two edits above, by whoever may touch `helpers.rs`.
- The app test that counts twelve launches with the clock held (see above).
- The renders, the frame times and the minute with Wall Sim.
- The words: `docs/design/looks.md`, `docs/terms.json` and the glossary, the guide's line that midnight
  goes by the computer's clock, the counts of looks and patterns in the README, docs and site,
  and `CHANGELOG.md`.

## Line for the looks page

Midnight over the shelf: rockets go up and light the wall round them, as many as the clock strikes on
the hour, faster and faster from eleven, with a two minute finale at midnight.
