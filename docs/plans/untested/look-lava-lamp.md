# look-lava-lamp: Lava lamp

Written 2026-12-22, **not built or run**. No cargo command was run. The drawing's maths was tried
as a separate Python copy (field, level, colours, periods) to choose the numbers and to look at
the picture; that copy is not the Rust, and is not proof of it.

## Files changed

- `crates/lumap-sources/src/generator/library/lava_lamp.rs`: new, the drawing.
- `crates/lumap-sources/src/generator/library/lava_lamp_tests.rs`: new, its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::LavaLamp` (`lava_lamp` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), category Nature, label.
- `crates/lumap-core/src/looks.rs`: the look, at the end of the Nature group.
- `crates/lumap-core/src/looks_tests.rs`: the count, 59 to 60.
- `crates/lumap-core/src/project/tests.rs`: `GeneratorKind::ALL.len()`, 63 to 64.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-lava-lamp.md`: the note.

No `SCHEMA_VERSION` bump: the kind is written by name (serde, `snake_case`), so no old file
contains it and none reads differently. An older lumap cannot open a show that uses it, as with
every look added before. `GeneratorKind` has no other `match` without a `_` arm.

### The four checks for people

1. **Brightness never rises more than three times a second.** The rule used here is a rise of 0.05
   of full light, half of what counts as a flash. A place brightens when wax passes over it. Each
   of the seven blobs passes a height twice in 83 to 117 s of the look's own time, so at speed 10
   (the most any address allows) all seven together pass about 1.5 times a second. The bass has no
   jumps (a slow average). A beat, at most three a second (`BEAT_GAP_LEAST` in
   `crates/lumap-session/src/pulse.rs`), adds one glow that starts from nothing and is about 0.04
   of full light at its height, under a flash. In the Python copy, 60 s at speed 10 with
   three beats a second gave at most three rises of 0.05 in any second at any pixel, at five shapes.
   Counting rises as small as 0.02 it gave four in places.
2. **Nothing is white.** The hottest wax is orange: red at most 0.94, green about 0.45 and blue
   about 0.35 of full with a white tint and the loudest music; a tint only darkens it.
3. **Eased.** No blob appears, leaves or starts again: each goes up and down for ever, and the
   wax's level moves smoothly. The look does not fade itself in: like every look it is told the
   time, not when it was put up, so a cue's crossfade does that.
4. **The tests that loop over every look or kind** (read, not run):
   - `looks_tests.rs`: unique name, has a look, speed over 0, label equals the look's name, a
     plain id. It is not `audio_reactive` as it comes, so the list of dancing looks is unchanged.
   - `project/dial_tests.rs`: it has no dial, so the list there is unchanged.
   - `project/flashing.rs`: no rate of its own, so it is drawn at the speed set, up to 10.
   - `flash_tests.rs`: see 1.
   - `wall_tests.rs`: no loop, so no jump at 12 or 20 s; drawn 256 by 256 when no shape is known.
   - `generator/mod.rs`: same picture twice, moves between 1.25 and 2.3 s, tint and alpha kept,
     quiet music equals none, any shape, cost against the other looks.
   - `parity_all_content.rs`: through the look list; lit well over its 20 pixels.
   - `ui_tests/looks_tests.rs`: its own test, below.

## Tests written

`cargo nextest run -p lumap-sources generator::library::lava_lamp`

- `the_wax_keeps_its_area_for_ten_minutes_and_never_touches_the_glass`
- `blobs_join_and_part`
- `it_is_never_white_and_the_water_is_black`
- `it_is_hot_below_and_cool_above`
- `no_place_brightens_more_than_three_times_a_second_at_the_fastest_speed`
- `the_wax_swells_with_the_bass_and_glows_on_the_beat_without_a_jump`
- `more_wax_covers_more_and_the_amount_is_held_in_range`
- `it_draws_the_same_picture_twice_at_any_size`

`cargo nextest run -p lumap-app the_lava_lamp_goes_on_the_chosen_surface`

- `the_lava_lamp_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

The shared ones: `cargo nextest run -p lumap-core looks dial flashing source_transport_params`,
`cargo nextest run -p lumap-sources generator::`, and
`cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Library, Looks: the tile "Lava lamp" is in Nature. Tiles are wide, so it shows the seven-blob
  lamp. Does it read as a lava lamp at that size?
- On a door, a square and a shelf: two blobs reach for each other and join; the pool and the cap
  look like wax, not like a lit bar.
- Turn on Move with the music with a song: the wax swells and glows softly on the beat.
- `cargo test -p lumap-sources --release -- --ignored --nocapture generator_costs`: its line. The
  to-do also asks for 600 frames at 960x540 and a minute with Wall Sim open.

## To check on the real rig

- On a door and on something round: no lit rectangle, and the water is as dark as the wall.
- The pink at the top is the darkest wax: is it bright enough on a coloured wall?
- Is it slow enough to be calm, and quick enough to be seen moving? A blob takes about 80 s to
  rise from end to end at speed 0.6, most of it in the middle 50 s.

## Least sure of

- Nothing was compiled. The likeliest complaints are clippy's, in the two new files.
- The numbers the tests assert were chosen with the Python copy. The margins are fair, but the
  brightness one is met exactly at 16 by 64 (three rises in a second, where four fail).
- That the bass is a slow average was read in `audio/live_ear.rs` (2 s). For lumap's own players it
  comes from `bar_energy` of the room's ear, which was not read.
- The time of the ten-minute test and the brightness test in a debug build: a few seconds each.
- Cost a frame was not measured. It is nine blobs a pixel with an early way out, and 1600 more
  places measured and sorted once a frame.
- A strict reading of "nowhere may brightness rise more than three times a second" counts the
  small glow of a beat on top of passing wax. See check 1.
- A round lamp gets two blobs and a tall or wide one seven, changing at 1.35 to 1, as the to-do
  asks; a surface resized across that line jumps from one to the other.

## Left on the to-do

- **The dial "How much wax".** It needs `generator/helpers.rs`, which this change may not edit, and
  a dial that does nothing must not be shown. The drawing takes the amount already
  (`wax(t, c, color, pulse, amount)`, 0 to 1, 0.5 as it comes). To wire it:
  - `generators.rs`, in `dial`: `Self::LavaLamp => Some(Dial { label: "How much wax", range: (0.0, 1.0), default: 0.5, whole: false }),`
  - `library/mod.rs`: `pub(super) mod lava_lamp;`, and in `lava_lamp.rs`
    `pub(in super::super) fn wax`.
  - `helpers.rs`, in `render_tuned`: `(GeneratorKind::LavaLamp, Tuning { dial: Some(d), .. }) => library::lava_lamp::wax(t, Canvas::new(width, height), color, pulse.clamped(), f64::from(d)),`
    and `library` in its `use super::{..}`.
  - `project/dial_tests.rs`: add it to the list of dials, after `Stars` (the order of `ALL`).
  - Then the UI test that finds the dial by its label.
- Frame time measured, and the renders looked at.
- `docs/terms.json` needs "Lava lamp" (`cargo xtask check-site-docs` wants every look's name
  explained); the counts 59 looks and 63 patterns in README.md, `docs/design/looks.md`,
  `docs/design/media.md` and the site; the line in the looks page; CHANGELOG.md; What's new.

## Line for the looks page

**Lava lamp**: soft blobs of orange and pink wax that rise, join, part and sink on black, as
slowly as the real thing.

## Second reading

2026-12-22, by an agent that did not write it. **Read, not built or run**: no cargo command was
run. The figures come from a separate Python copy of the drawing; they are not proof of the Rust.

Checked: every line of the diff against the definitions it uses (paths, visibility, signatures,
types), the places a `GeneratorKind` is registered, and the tests that loop over every kind.

### Changed in this reading

- **The dial is wired**, so "The dial" under "Left on the to-do" is done except for its UI test.
  `generators.rs` `dial`: "How much wax", 0 to 1, 0.5 as it comes. `library/mod.rs`:
  `render_dialled` has the lamp's arm and `render` passes `None`. `lava_lamp.rs`: `draw` takes the
  dial. `dial_tests.rs`: the lamp is in the list. `helpers.rs` is untouched.
- **A softer edge**: `SOFT` in `lava_lamp.rs`, 0.04 of the short side where it was 0.012.
- Tests: `the_dial_sets_how_much_wax_and_its_default_is_the_lamp_as_it_comes` and
  `the_dial_dragged_end_to_end_in_a_second_is_one_soft_rise`. No test was loosened.

### The four checks

1. **Flash.** By `flash_tests.rs` (a rise and fall of 0.1 of full light, averaged over a place an
   eighth of the picture across, in a quarter of the places, at speed 10, limit three a second): at
   four shapes, the dial at 0, 0.5 and 1, with and without three beats a second, over 90 s, no
   quarter of the places passed **one** a second, and no single place did. That was with the old
   edge. A stricter count, single points at half that rise, in 400 s: with the old edge up to
   four a second on a 1 to 2 door and six at 1 to 4; with the new edge three at most in the runs
   that finished (1 to 4 with the dial at 1 did not). So the margin is wide by the repository's
   rule; by the stricter one there is none left over at 1 to 4 and speed 10, and it is measured,
   not proved for all time. The writer's own brightness test draws so small that a pixel is wider
   than the edge at 16 by 64, so it still meets its limit exactly there (three; four fails).
   No arm was added to `flashing.rs`.
   - *The beat.* The glow is at most 6 % of the wax's own light: about 0.03 of full light, under a
     third of a flash. It starts from nothing on the beat. It is not perfectly smooth: at 30
     pictures a second the first picture after the beat has about two thirds of it, and with
     beats a third of a second apart the last 39 % of a glow drops at once as the next begins.
     Even the whole glow in one picture would not be a flash.
   - *The dial.* It changes only the blobs' size, so a step moves each edge a little and never cuts
     to another moment. Dragged end to end in a second, a place rises once at most. Even a jump
     from end to end changed 6 of 64 places by 0.1, where a flash needs 16. It is not in
     `dial_sets_its_length`.
2. **White.** The brightest wax with the loudest music is red 238, green 110, blue 85 of 255; a
   tint only darkens it. `it_is_never_white_and_the_water_is_black` asserts it.
3. **Easing.** No blob starts, ends or comes round with a jump. The look has no fade of its own;
   a cue's crossfade does that. A surface resized across 1.35 to 1 goes from two blobs to seven
   in one step: a resize is a person's act.
4. **Loops.** Counts, category, label and look are there. `a_dial_at_its_default_draws_the_look_it_always_was`
   in `helpers_tests.rs` now takes the lamp in, and both ways draw through the same function.

### Cost

Not measured. Each pixel asks nine blobs, with two divisions each, which is of the order of the
other per-pixel looks and far from ten times the middle one, which is all that
`no_generator_costs_many_times_what_the_others_do` refuses. A show draws about 65,000 pixels a
look, not 960x540; at 960x540, eight times that, 8 ms depends on the workers and must be measured.
The 1600 places are about a fortieth of the pixels at the usual size; sorting them all is more
than needed (`select_nth_unstable_by` would do), but it is not where the time goes. Left as it is.

### What a build is most likely to reject

Clippy in the two test files; the `f64` inferred in `Lamp::field`. The docs gate will want
"Lava lamp" in `docs/terms.json` and "How much wax" in `docs/ordinary-names.txt`.

**Verdict: ready for the proving lane**, after a third reader has read the new tests and the
wider edge: it is light on people. Look at the edge on a real picture: it is softer than drawn.

## Third reading

2026-12-22, by an agent that wrote none of it. **Read, not built or run**: no cargo command was run.
The figures come from a new copy of the drawing (its own maths, tint, dither and rounding to bytes),
written from the Rust; they are not proof of the Rust.

**Read as a compiler.** The second reader's lines and both test files against `render_dialled`,
`render_told`, `render_tuned`, `Tuning`, `Dial`, `FrameSource::configure` and all seven fields of
`SourceKind::Generator`. No fault was found, and none of the clippy complaints feared in the test
file. The `f64` in `Lamp::field` is settled by the sums before `hypot` is called.

**Flash.** Counted as a rise of a tenth of full light after a fall of a tenth, 30 pictures a second,
bass at half, and a beat glow that may be anything in any picture (the worst choice for each point
is taken, so no music can do worse). A place is an eighth of the picture each way.

| Shape | Speed | Dial | Minutes each | Most in a second, a single point | A place |
|---|---|---|---|---|---|
| 1:4 | 10 and -10 | 0, 0.5, 1 | 5 | 3 | 2 |
| 1:4 | 10 | 0.4, 0.5, 0.6, 1 | 60 | 3 | 2 |
| 1:2 | 10 and -10 | 0, 0.5, 1 | 5 | 2 | 2 |
| 1:1 | 10 and -10 | 0, 0.5, 1 | 5 | 1 | 1 |
| 16:9 | 10 and -10 | 0, 0.5, 1 | 5 | 2 | 1 |

So the run that had not finished (1:4, dial at 1) keeps the rule. **The margin of a single point at
1:4 is thin**: the closest four rises in an hour took 32 pictures, where under 30 would break the
rule. That is measured, not proved for all time. A place has room to spare. 1:4 is the narrowest
picture a look is ever drawn at (`size_at_aspect`).

At half that rise (0.05), which is not the rule, single points at 1:4 do pass three: four a second
without a beat and up to six with the worst one. The second reading's "three at most" and the
comment on `SOFT` that said so were too kind; the comment is changed.

**The dial.** Dragged through 20 steps in a second at speed 10 and -10, from 30 moments of the
look, up, and up and down again: three at most for a point (1:4), one for a place. Thrown from end
to end six times in a second, it is three flashes made by hand, and points at 1:4 and 1:2 reach
four, a place three.

**The test at 16 by 64 is not at its limit.** It counts three in a second, but the closest four take
67 pictures, over twice the 30 that would fail, and the count is three for any step from 0.045 to
0.055. Rounding cannot move that, so the look was not made calmer for it.

**Would the tests fail?** With the periods halved, the brightness test fails at 16 by 64. With the
old edge (0.012) every test still passed, so nothing held `SOFT`; the size 32 by 128 was added to
the brightness test: four rises in 28 pictures with the old edge, 50 with this one. The drag test
fails if a step of the dial cuts to another moment (jumps of 0.13 to 0.16 where 0.06 is allowed) or
if the dial does nothing. The numbers the other tests assert held in the copy with the softer edge;
the closest is black water on the shelf with loud music, 0.445 of it where over 0.4 is asked.

**Changed:** two comments in `lava_lamp.rs`, one size in `lava_lamp_tests.rs`. The drawing is as the
second reader left it.

**Still missing:** the UI test that finds the dial "How much wax" by its label, which the to-do asks for.

**Verdict: ready for the proving lane.**
