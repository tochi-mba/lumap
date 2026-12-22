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
