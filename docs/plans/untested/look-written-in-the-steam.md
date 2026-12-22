# look-written-in-the-steam

Written 2026-12-22, not built or run. The first stand-alone part: the look without words. It draws
a heart, a smile and a flower, which is what the to-do asks for "with no text set".

## Files changed

- `crates/lumap-sources/src/generator/library/written_in_the_steam.rs` (new): the drawing and its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: the `mod` line (`pub(super)`, so `helpers.rs` can reach it) and one arm.
- `crates/lumap-sources/src/generator/helpers.rs`: one arm in `render_tuned` for the dial, and its `use`.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WrittenInTheSteam` (`written_in_the_steam` in a file).
- `crates/lumap-core/src/project/generators.rs`: `ALL` (64), `dial`, `category` (Romance), `label`.
- `crates/lumap-core/src/looks.rs`: one `Look`, last of the Romance group.
- `crates/lumap-core/src/looks/occasions.rs`: found by "valentine", "love", "romantic", "date".
- Pinned lists and counts: `crates/lumap-core/src/looks_tests.rs` (60 looks), `crates/lumap-core/src/project/tests.rs` (64 kinds), `crates/lumap-core/src/project/dial_tests.rs` (who has a dial), `crates/lumap-app/src/editor/ui_tests/content_tests.rs` ("Romance (3)").
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.
- `todo/look-written-in-the-steam.md`: rewritten to what is left.

No `SCHEMA_VERSION` bump: an old file never holds the new kind, nothing it does hold is read
differently, and the dial is the optional field that is already there. An older lumap cannot open a
show that uses the look, as with every look added before it.

## Tests written

`cargo nextest run -p lumap-sources generator::library::written_in_the_steam`

- `strokes_appear_in_order_and_nothing_clears_before_the_finger_comes`
- `drops_run_down_from_the_lines_and_stay_on_the_surface`
- `the_mist_is_low_and_only_a_bead_of_water_is_brighter` (the white and brightness assert)
- `no_point_brightens_more_than_three_times_a_second_at_full_speed`
- `the_mist_creeps_back_and_it_starts_again_without_a_jump`
- `the_dial_is_the_minutes_the_mist_takes_to_come_back`
- `music_fills_the_bead_and_a_beat_alone_changes_nothing`
- `it_draws_the_same_picture_twice_and_fits_any_shape` (determinism and size)

`cargo nextest run -p lumap-app written_in_the_steam_goes_on_the_chosen_surface_and_one_undo_takes_it_off`

Existing tests this look meets, and why it should pass them:

- `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: the mist is
  at most 0.34 as brightness, 0.095 of full light as that test counts light, and lines go down from
  there to black. A flash there needs a swing of 0.1. Only the beads are brighter, and they are far
  smaller than one of its 64 places, of which a quarter would have to flash.
- `wall_tests.rs`, `no_look_jumps_where_its_loop_comes_round` (12 s, 20 s): the finger moves on
  evenly at both. Its own loop end is in the look's test. `a_scene_from_a_tall_photograph_is_drawn_tall`: it keeps the square native size.
- `generator/mod.rs`: `every_generator_is_deterministic_and_consistent` (the finger touches at
  0.8 s, so 1.25 s and 2.3 s differ; the tint goes through `Canvas::shade`),
  `no_generator_costs_many_times_what_the_others_do`, `silence_draws_every_look_as_it_always_has`,
  `a_picture_is_drawn_at_the_shape_it_is_asked_for`.
- `helpers_tests.rs`: `told_nothing_...` and `a_dial_at_its_default_...` (the dial counts whole
  minutes, so its default is exactly 4 whichever way it is reached).
- `generator/looks.rs`, `the_look_generators_render_...`: counted as drawn in `library/`.
- lumap-core `looks_tests.rs`, `looks/occasions_tests.rs`, `project/tests.rs`,
  `project/dial_tests.rs`, `project/flashing.rs`: unique name, one label, the lists above.
- `parity_all_content.rs`, `all_45_looks_render_end_to_end...`: the mist lights every pixel of the surface.

## To check by hand in the app

- Library, Looks, Romance: the tile "Written in the steam" shows grey mist with a heart half drawn.
- One click puts it on the chosen surface; Undo takes it off.
- Its settings show Speed, Tint, Move with the music, and "Mist comes back after, in minutes"
  (1 to 15, starts at 4). At 1 and speed 1, it all starts again after a minute.
- On a wide wall the three pictures stand in a row, on a door one under the other.

## To check on the real rig

- On a panel or a mirror-sized surface: is the mist soft and low enough in a dark bedroom, and are
  the clear lines easy to read from across the room?
- Does the finger go at a believable speed, and does the bead of water read as water?
- Does the mist stop exactly at the surface's real edges?

## Least sure of

- A Python copy of the geometry was run to look at the picture and tune it, with flat mist in
  place of the noise. In it no point rose more than twice in a second at speed 10, and the probes
  of the stroke-order test held. The Rust was not run; the copy may differ from it.
- "Rise" is measured as a tenth of full brightness (26 of 255) up from the last low. Smaller
  wobbles are not counted.
- The still mist is kept in one `TimedLayer`, which holds one size. Two surfaces of different
  shape, or a wall and its Library tile, work it out again on every frame: two noise lookups a
  pixel, on one thread. Not measured. At 960x540 that may pass 8 ms.
- `Canvas::dots` holds three values a pixel and this look uses two of them, to reuse the buffer.
- Turning the dial after the first few minutes moves the look to another point of its cycle, so
  the drawing can jump while the slider is dragged. It is never a flash (the mist is under a tenth
  of full light) but it is not eased. Easing it would need the look to remember something.
- At Speed 0 to 4 in the app the writing takes 21 s down to 5 s; over OSC it can go to 10.
- Lines a compiler or clippy might stop at: `pub(in crate::generator) fn draw` reached through
  `pub(super) mod`; the closures in `draw` that borrow `pane`; `a.1 .1` in `drop_from`.
- The offline helper that picks looks by the words of their blurb now has one more blurb with
  "mirror", "window" and "door" in it. Its scoring was read; its tests were not.

False or stale in the to-do:

- "a new file in `crates/lumap-sources/src/generator/`": new looks live in `generator/library/`.
- The blurb it gives says "Type the words in its settings". There is nowhere to type them, so the
  blurb here does not say it.
- `docs/reference/whats-new/0-17.md` does not exist yet.
- "With music each letter begins on a beat" cannot be done by a look today: it is told how hard a
  beat hits now, not when the beats fall. The bead of water swells with the slow body of the music.

## Left on the to-do

Words of your own (`looks-short-text`), the hand-drawn alphabet, wrapping and refusing long text,
letters on the beat, the try-out card, the preview still, and the measured cost. The to-do says so.

## Line for the looks page

**Written in the steam**: a finger nobody has draws a heart, a smile and a flower on fogged glass,
drops run down from the lines, and after a few minutes the mist has covered them and it starts again.
