# look-flame-organ: a row of flames along the shelf

Written, not built or run. This is the first part only: the row of flames, burning by itself. It
does not answer the music yet, and why is under "Least sure of".

## Files changed

- `crates/lumap-sources/src/generator/library/flame_organ.rs` (new): the drawing and its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line and the arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::FlameOrgan` (`flame_organ` in a
  file). No `SCHEMA_VERSION` bump: the enum is written by name and no old file holds this one.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), category Party, label.
- `crates/lumap-core/src/project/flashing.rs`: `FlameOrgan => 1.5`, so it runs no faster than speed 2.
- `crates/lumap-core/src/looks.rs`: the look, last of the Party group.
- `crates/lumap-core/src/looks_tests.rs` (60 looks) and `project/tests.rs` (64 kinds): the counts.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one UI test.
- `todo/look-flame-organ.md`: what is left, at the top.

## Tests written

All in `flame_organ.rs`: `cargo nextest run -p lumap-sources generator::library::flame_organ`

- `one_loud_note_stands_one_flame_up_and_leaves_the_rest_low`
- `the_pilot_lights_are_blue_and_never_go_out`
- `a_flame_is_blue_at_the_root_and_yellow_at_the_tip`
- `nothing_is_white_and_most_of_a_resting_row_is_black` (a shelf, a wall, a square, a door, a small picture)
- `a_shelf_gets_sixteen_flames_and_a_door_five`
- `a_flame_licks_up_and_sinks_slowly_and_the_same_moment_is_the_same_picture`
- `the_music_changes_nothing_until_the_source_smooths_it`
- `no_place_on_a_flame_brightens_more_than_three_times_a_second_at_any_speed`

In the app: `cargo nextest run -p lumap-app the_flame_organ_goes_on_the_chosen_surface_and_one_undo_takes_it_away`

Tests that were there and loop over every look or kind, read and not run:

- `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: held at
  speed 2, every flame moves with one sway of under 0.6 turns a second and passes a place at most
  twice a turn; a lick takes over a second to rise. A quarter of the picture never does it at once.
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round`: nothing loops. A lick is a pilot light
  at both ends of its turn. `a_scene_from_a_tall_photograph_is_drawn_tall`: the size is the 256 square.
- `generator/mod.rs`: the same input draws the same picture, it moves, the tint and alpha are the
  canvas's own, any shape is drawn, silence is `render_sized`, and the cost is one body and three
  glows a pixel.
- `helpers_tests.rs`: no dial and no hour, so it draws what `render_live` does.
- `looks.rs` (generator), `the_look_generators_render_and_the_first_batch_kinds_do_not`: it counts the
  `library` folder since `crew5/base` was brought up to date.
- lumap-core `looks_tests.rs` (name, label, blurb, speed, source id), `dial_tests.rs` (no dial),
  `project/tests.rs` (labels), `flashing.rs` (fastest speed 2, over the 1.2 asked for).
- `parity_all_content.rs`, `all_45_looks_render_end_to_end_through_source_set_and_scene`: the pilot
  lights alone should light more than the 20 pixels it asks for at 64x36.

A stand-in for the drawing was written in Python and looked at and measured, to choose the numbers.
It is not the Rust and proves nothing about it. In it, over a minute at speed 2, no pixel
brightened more than three times in a second, even counting steps of 0.004 of full light.

## To check by hand in the app

- Design, Library, Looks: the "Flame organ" tile reads as a row of flames of different heights.
- On a shelf, a square and a door: 16, 8 and 5 flames, standing on the bottom edge, none cut off.
- Speed 0.5 to 2 is calm to lively. At 4 the settings say it is drawn no faster than speed 2.
- "Move with the music" changes nothing yet, and the tile has no music badge.
- Frame time in a release build at 960x540: 600 frames, the median, the worst and the first.

## To check on the real rig

- The bottom edge of the shelf: the blue roots sit on it and do not spill under it.
- From across the room it looks like fire, and the blue pilots can be seen on the real paint.
- Nobody finds it restless to sit beside for five minutes.

## Least sure of

- **Why it is deaf.** The pulse a look is given drops to nothing whenever the sound is under a
  hundredth of full, frame by frame (`PulseFollower::hear` in lumap-session), and lumap's own meter is
  the peak of the last block. By reading, short sounds with silence between them would throw a
  flame up and down as often as they come. The drawing has no memory to stop that and
  the generator source belongs to another crew, so I left the music out instead of risking it. If
  the lead wants it, it is a dangerous kind: build it and test it first.
- `flashing.rs` is part of the flash limit. The line only holds this look slower; its 1.5 is not a
  measured rate of a quarter of the picture as the others are, but what keeps every single place
  under three a second.
- The number in each test's assert comes from the Python stand-in; the Rust may differ by a pixel.
- `g.size = (w, h)` in a test sets a private field of `GeneratorSource` from a module below it, as
  `flash_tests.rs` does one level up.
- Library tiles far down the list: the UI test clicks the tile by its name as its neighbours do.
- No dial, on purpose. Moving the count of flames moves every flame, so a drag from one end to the
  other would sweep them past one place many times in a second. The to-do has a way to draw it safely.
- The frame time. Not measured.

## Left on the to-do

The music, the dial, the final blurb with "plays the music", the docs, `CHANGELOG.md`, the frame time,
and the renders at door, shelf and square shapes. It is written at the top of the to-do.

Claims in the to-do that were wrong or are out of date:

- Only the Audio scope uses the bands: Now Playing does too (`now_playing/mod.rs`).
- Music from other apps gives only a level: `hear_music` now passes on 16 bands when the live ear hears
  the sound. It can still be a level alone, so something is needed for that case.
- Holding a fall to a fifth of a second keeps a drum roll from flashing: not by itself.
- `blackbody` for the flame: it ends in pure white, so this look has colours of its own.
- `brightest` and `black_share` are private to `wall_tests.rs`: this file has its own.
- The settings say "This look needs the music to do anything": no such words are in the code.
- It leaves out `flashing.rs`, which this look needs.

## Line for the looks page

Flame organ: a row of small blue flames along the bottom of a shelf that lick up yellow, one after another.
