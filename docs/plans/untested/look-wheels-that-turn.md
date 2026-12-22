# Wheels that turn (look-wheels-that-turn)

Written 2026-12-22, **not built or run**. No cargo command was run. The drawing's arithmetic was
copied into a throwaway Python script and its numbers and one still picture looked at; that
checks the sums, not this code.

## Files changed

- `crates/lumap-sources/src/generator/library/wheels_that_turn.rs` (new): the drawing and its tests.
- `crates/lumap-sources/src/generator/library/mod.rs`: its `mod` line and its arm.
- `crates/lumap-core/src/project/source_types.rs`: `GeneratorKind::WheelsThatTurn`
  (`wheels_that_turn` in a file). No `SCHEMA_VERSION` change: the kind is a new serde name that
  no older file contains, and nothing else about the format moves.
- `crates/lumap-core/src/project/generators.rs`: `ALL` (63 to 64), `category` (Illusions), `label`.
  No `dial`, `cycle`, `has_beginning` or `knows_the_hour`.
- `crates/lumap-core/src/project/tests.rs`: the count of `ALL`, 63 to 64.
- `crates/lumap-core/src/looks.rs`: the look, last of the Illusions.
- `crates/lumap-core/src/looks_tests.rs`: the count of looks, 59 to 60.
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs`: one new test.

**Two existing tests fail until their files are changed.** Both assume no Library look exists;
any look in `library/` meets the first, any Illusion there the second. The files are other looks'
files, so they were left alone. The change each needs:

- `generator/looks.rs`, `the_look_generators_render_and_the_first_batch_kinds_do_not`: before
  `.is_some();`, add
  `.or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))`.
- `generator/illusions.rs`, `every_illusion_renders_and_honors_tint`: it unwraps
  `illusions::render` for every kind in the category. Draw through the generator instead, which
  still covers every illusion:
  `let f = super::super::render_sized(kind, 1.25, [1.0; 4], 48, 48);` and
  `let tinted = super::super::render_sized(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 16, 16);`.

`cargo xtask check-docs` will also ask for the new counts (64 patterns, 8 optical illusions, 60
looks) in `docs/design/looks.md` and `docs/design/media.md`.

### The four checks for a room with people in it

1. **Brightness rises.** The only thing that changes is the contrast, once every 60 s at speed 1
   and every 6 s at speed 10 (the fastest any generator runs): 6 s out and 6 s back at speed 1,
   0.6 s each at speed 10. So a place rises at most once in 6 s. The fade is worked out in light
   round the ring's own mean, so the wall's total light stays about the same through it. The
   music is not read at all. No limiter of its own, and no entry in `project/flashing.rs`.
2. **White.** The lightest step is 75 % of full light; its brightest byte by the sums is 235 of 255.
   `no_part_of_it_is_full_white_and_what_is_between_the_wheels_is_black` holds it at 240 or under,
   and the picture's mean light under 35 %.
3. **Eased, no jump.** The contrast is a smooth step both ways and the minute comes round while
   it is on its way back. A picture begins at about three quarters of its contrast, not at none, so one
   held at speed 0 from its start still shows wheels.
4. **Tests that loop over every look or kind** (each read; expected to pass unless said):
   - `lumap-core` `looks_tests.rs`: unique name, has a look, speed above 0, plain source id,
     label equal to look name; not music reactive, so not in the party list. Count bumped.
   - `project/dial_tests.rs`: no dial, so its exact list of dials holds.
   - `project/tests.rs`: count bumped, label unique.
   - `project/flashing.rs`: `None`, so it runs at the speed it is set to, up to 10.
   - `generator/flash_tests.rs`: see 1.
   - `generator/wall_tests.rs`: seams at 12 s and 20 s are in the hold, so the frames are the same;
     `native_size` stays 256x256, which `a_scene_from_a_tall_photograph_is_drawn_tall` demands.
   - `generator/mod.rs`: `every_generator_is_deterministic_and_consistent` wants 1.25 s and 2.3 s to
     differ. They do, because the return from the fade ends at 2 s; that is one reason it does.
     The cost test: one `hypot` and one `atan2` a pixel, as the radar.
   - `generator/helpers_tests.rs`: told nothing, it draws what `render_live` does.
   - `generator/looks.rs` and `illusions.rs`: **fail**, see above.
   - `crates/lumap-render/tests/parity_all_content.rs`: lit at every moment, deterministic.
   - the app's `ui_tests/looks_tests.rs`: loops over nothing; one test added.

## Tests written

`cargo nextest run -p lumap-sources generator::library::wheels_that_turn`

- `the_four_levels_come_in_order_round_every_ring_and_the_next_runs_the_other_way`
- `nothing_moves_while_the_contrast_holds`
- `the_contrast_goes_and_comes_back_softly_once_a_minute`
- `a_fade_leaves_one_even_grey_and_as_much_light_as_before`
- `no_part_of_it_is_full_white_and_what_is_between_the_wheels_is_black`
- `the_shape_of_the_surface_picks_how_many_wheels`
- `the_music_does_not_touch_it_and_the_same_moment_is_the_same_picture`

`cargo nextest run -p lumap-app the_wheels_that_turn_go_on_the_chosen_surface`

- `the_wheels_that_turn_go_on_the_chosen_surface_and_one_undo_takes_them_off`

The loops over every look:
`cargo nextest run -p lumap-core looks project` , `cargo nextest run -p lumap-sources generator`
and `cargo nextest run -p lumap-render --test parity_all_content`.

## To check by hand in the app

- Design, Library, Looks, Illusions: the tile "Wheels that turn" shows ringed wheels, not a grey smear.
- On a door shape there are two across and six down; on a square, two and two; all round.
- Speed 0.2 fades every five minutes; speed 0 holds the picture where it is.
- "Move with the music" on: nothing changes.

## To check on the real rig

- A photograph of one wheel: four steps, in order, clearly apart (black, dark grey, white, light grey).
- From 3 m, looking at one wheel, do the others seem to turn? If not, the wheels are too small or
  the lamp in the room lifts the black.
- A phone's film of 20 s in the hold shows nothing moving.
- The fade is not noticed as a blink.

## Least sure of

- Whether it seems to turn at all. The drawing follows `any-angle.md` 2.1, but plain ring sectors are a
  weaker form than Kitaoka's curved ones, and no person has judged it.
- The size. At 256 pixels' worth a door's wheel is about 65 pixels across and its innermost steps
  under 4 pixels wide, so they may look soft on a large door.
- "Six down a door, two on a box" is read as six rows and two across, so a door has twelve wheels
  (about 33 cm each on a 2 m door) and a square box four.
- `sent` is written here as an sRGB curve of its own: `canvas.rs` has none.
- `_pulse` is taken and not used so the dispatcher's arm is like every other look's, and so
  `library/mod.rs` has no unused parameter while this is the only look in it.
- A compiler or clippy might question: the `within` closure over `&[f64]` handed to `position`
  on `RINGS.windows(2)`, and `flat_map(|p| &p[..3])` in a test.
- The UI test compares every surface after Undo with those before the click; it assumes choosing
  a look is one undo step, as the test beside it for Somebody's in there does.

## Left on the to-do

- **The wheel size dial.** A look in `library/` is not told its dial: `render_tuned` in
  `generator/helpers.rs` must pass `tuning.dial` on, and `dial()` and the exact list in
  `project/dial_tests.rs` must name the look. It also cannot be in centimetres as written: a
  look is told the shape of its surface, never its size. "Wheels across" would be true.
- Claims in the to-do that the code does not bear out: a `native_size` of 512 would break
  `a_scene_from_a_tall_photograph_is_drawn_tall`, and `size_for` would stop shaping the picture to the
  surface, so the wheels would be ovals on a door; "one drawing, then a held frame" happens
  only at speed 0, at any other speed the same picture is drawn again each frame.
- The hover text of "Move with the music" says a look swells; for this one it does nothing.
- Words in `looks/occasions.rs`: none suits it honestly; its name, group and blurb find it.
- The still in `docs/images/looks/`, the guide's line and counts, the changelog, a card in `tryout/`,
  and the measured cost (`generator_costs`).

## Line for the looks page

**Wheels that turn**: a panel of still wheels that seem to turn slowly at the edge of your sight and
stop when you look straight at them; film it, and nothing in the film moves.
