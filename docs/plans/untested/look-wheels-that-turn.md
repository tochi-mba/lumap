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

**Two existing tests need `crew5/base` at `0f7acac` or later**, which this branch was cut before:
`the_look_generators_render_and_the_first_batch_kinds_do_not` (`generator/looks.rs`) and
`every_illusion_renders_and_honors_tint` (`generator/illusions.rs`) draw the Library's folder too
from there on. Without that commit both fail on this look.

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
   - `generator/looks.rs` and `illusions.rs`: need `crew5/base` at `0f7acac`, see above.
   - `crates/lumap-render/tests/parity_all_content.rs`: lit at every moment, deterministic.
   - the app's `ui_tests/looks_tests.rs`: loops over nothing; one test added.

## Tests written

`cargo nextest run -p lumap-sources generator::library::wheels_that_turn`

- `the_four_levels_come_in_order_round_every_ring_and_the_next_runs_the_other_way`
- `nothing_moves_while_the_contrast_holds`
- `the_contrast_goes_and_comes_back_softly_once_a_minute`
- `at_the_fastest_speed_every_step_brightens_only_once_in_six_seconds` (added by the second reader)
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

## Second reading

2026-12-22, by an agent that did not write it. **Nothing was built or run**; no cargo command was
used. The whole diff was read against the source, and the drawing's sums were copied into a Python
script to check the numbers the tests assert.

**Checked as a compiler**
- `RINGS.windows(2).position(within)`: each item is a `&[f64]` and the closure's parameter is
  written as one, so the types agree. The ring is found on every pixel between the rim and the last ring.
- `flat_map(|p| &p[..3])`: `p` borrows from the frame, not from the closure, so the slice may leave
  it; `max()` gives a `&u8`, and both asserts read it with `*`.
- Imports, `Canvas`, `cover`, `smoothstep`, `Frame::pixel` and `AudioPulse`'s four fields are visible from
  `library/` and called as they are defined. The kind is in the enum, `ALL` (64), `category` and
  `label`; no other `match` over `GeneratorKind` lacks a `_` arm. The cast lints and
  `many_single_char_names` are allowed for the whole workspace.
- The UI test uses the same helpers in the same order as its neighbours. `design_library` unfolds
  every category, so the tile is in the tree; choosing a look is one `edit_named`, so one Undo.
- It merges with `crew5/base` at `0f7acac` without a conflict.

**Fixed**
- `library/wheels_that_turn.rs`: one test added,
  `at_the_fastest_speed_every_step_brightens_only_once_in_six_seconds`. The flash test over every
  generator looks at the first three seconds, which at speed 10 is second 0 to 30 of the minute:
  it never reaches this look's fade. The new one draws through the source for twelve seconds.
- This file: the two failing tests it named are already answered in `crew5/base`.

**The four checks**
1. **Flash.** `GeneratorSource` holds the speed at 10 (`safe_speed`), so a minute is never shorter
   than 6 s. In each a step moves to the mean and back once: a dark step rises for 0.6 s on the way
   out, a light one for 0.6 s on the way back. That is one rise in 6 s, a sixth of one a second
   against a limit of three. Music is not read, and with no `cycle()` a song cannot take over its clock.
2. **White.** The brightest byte by the sums is 235, and the mean light is 0.21 on a square, held
   or faded. The test holds them at 240 and 0.35.
3. **Easing.** The contrast follows a smooth step out and back, and is the same a minute on, half
   way through its return, so the loop has no jump. The look itself is put up and taken off as
   every other is, at about three quarters of its contrast at time 0: it does not fade in from black.
4. **Loops.** Each test the writer lists was read against this look and is expected to pass, the
   two above once `crew5/base` is in.

**What a build is most likely to reject**: nothing found by reading; a pedantic lint in the new
file is the likeliest. `check-docs` will fail on the counts until the lane changes them.

**Left open**: whether the wheels seem to turn is for a person at the wall. The wheel size dial is
still on the to-do.

Verdict: `ready for the proving lane`

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::wheels_that_turn
Summary [   0.100s] 8 tests run: 8 passed, 1131 skipped
$ cargo nextest run -p lumap-app the_wheels_that_turn_go
Summary [   0.746s] 1 test run: 1 passed, 1320 skipped
$ cargo nextest run -p lumap-core
Summary [   2.078s] 1014 tests run: 1014 passed, 0 skipped
$ cargo nextest run --no-fail-fast -p lumap-sources
Summary [  34.960s] 1133 tests run: 1132 passed, 1 failed, 6 skipped
$ LUMAP_REQUIRE_GPU=1 cargo nextest run -p lumap-render
Summary [   3.989s] 108 tests run: 108 passed, 0 skipped
$ cargo nextest run -p lumap-app looks_tests content_tests
Summary [   8.065s] 33 tests run: 33 passed, 1288 skipped
```

- The one failure is `tests::another_room_light_draws_only_what_it_changes_again`, which draws a plain
  colour and a quote widget and no look. It was not run on the base, so whose it is is not shown.
- Every all-looks test passed, the flash count at speed 10 and the cost comparison among them.
- Cost: 1.34 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: no dial, so no drag to test.
- Not done: nobody has looked at its picture, on a screen or on the rig.
