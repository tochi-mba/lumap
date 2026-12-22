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
- `no_place_gets_brighter_more_than_three_times_a_second`: every pixel, speeds 1, 4 and 10, with
  and without a 170 beat song, started at each stage of the hour striking.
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
  construction. At speed 10 a place brightens once as the picture comes up, once for the knock on
  its half of the edge and once as the shutter uncovers it. The number has gone before the
  shutter turns, and the slats run across, so nothing sweeps past a place. The scenes breathe
  about 1.1 times a second at speed 10. The beat joins only once the start is over, and while
  music plays the breathing stops. The hour's knocks keep the clock's time, over a second apart.
  It is the pump every look has, so it rises once a beat: above 180 beats a minute it would pass
  three, as it would for every look.
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round` (12 s and 20 s: only slow breathing)
  and the last check of `a_scene_from_a_tall_photograph_is_drawn_tall` (256 by 256).
- `generator/mod.rs`: deterministic, animates (1.25 s against 2.3 s: still coming up at the
  first), tint and alpha, any shape, silence, cost.
- `helpers_tests.rs`: told nothing, and the dial at its default.
- `generator/looks.rs` and `illusions.rs`: they count the looks in `library/`.
- lumap-core `flashing.rs` (no rate of its own, so any speed), `looks_tests.rs`,
  `occasions_tests.rs` (the blurb says no occasion's word), `project/tests.rs`, `dial_tests.rs`.
- `parity_all_content.rs`: it draws at 0 s, which is why the look starts at 35 % and not black.

## Line for the looks page

Advent door: twenty-four numbered shutters, and one more stands open on a small lamplit scene
every day of December, today's knocking from the inside before it opens.

## Lines the lane must add

- Glossary (`docs/terms.json`): "Advent door", "A look: twenty-four numbered shutters, one more of
  them open every day from 1 to 24 December."
- Dial label for the names list: "Lamp warmth".
- `crates/lumap-core/src/looks/occasions.rs`, the christmas occasion's `looks`: add
  `"Advent door"`. Not needed for any test; without it, searching "christmas" does not find it.
- CHANGELOG: "New look: Advent door".
- The counts (59 to 60 looks, 63 to 64 kinds) and the generated docs.

## To check by hand in the app

- The tile in Design, Library: 24 shutters at 88 by 46 points. The digits are only just readable
  there; the to-do hoped for four or six shutters on the tile.
- Lamp warmth, dragged end to end: the light goes from cool to amber with no jump.
- Start again: the shutter closes, knocks twice and opens. The restart itself is a cut to the
  look at 35 %, as for any look that is started again.
- Set the clock to 23:59:50 on 30 November, 14, 24 and 25 December and watch midnight.

## To check on the real rig

- Read every number from the sofa on the real door.
- Whether the knocks are seen: each lifts one corner of the shutter by an eighth of its width.
- Whether the scenes are bright enough beside the painted shutters.
- Frame time in a release build (the to-do's 600 frames at 960x540); nothing was measured.

## Least sure of

- Nothing here was compiled. Likeliest complaints: type inference of the `from_fn` arrays in
  `draw`, and pedantic clippy on the scene functions.
- `SHEETS` is a process-wide list of the last four sizes. More than four sizes drawn at once would
  work a sheet out every frame. The lock is held while a sheet is made.
- The knock is a gap that opens and closes with light in it. The shutter's face does not shake,
  because moving strokes would brighten places again and again.
- A held hour (an hour held on the wall for a photograph) exactly on the hour draws today's
  shutter open; one held within eight seconds after the hour would draw it shut.
- At speed 0 from its first frame it stays at 35 % brightness with today's shutter shut.
- UI test: `Lamp warmth` and `Start again` are looked for with `query_all_by_label`, as
  `content_tests.rs` does for `Animation speed`.

## Left on the to-do

- Counting to another date: `todo/look-advent-door-any-date.md`. With it goes the UI test that
  types a bad date.
- A shutter tint of its own: the look's Tint colours everything, lamp and shutters alike.
- More than eight scenes; they come round three times in other colours.
- The look at a render through `lumap render`, the frame times, and the docs line and changelog.
- The lead's note asks which surfaces this look owns at Christmas: one door or cupboard front.
