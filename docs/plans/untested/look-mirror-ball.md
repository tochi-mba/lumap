# Mirror ball spots (part 1 of look-mirror-ball)

Written 2026-12-22, not built or run. The spots alone; the ball and the shared clock stay on the
to-do. Every number below about safety is arithmetic on the constants, not a measurement.

## Files changed

- `crates/lumap-sources/src/generator/library/mirror_ball_spots.rs` (new: the drawing and its tests)
- `crates/lumap-sources/src/generator/library/mod.rs` (its `mod` line and its arm)
- `crates/lumap-core/src/project/source_types.rs` (`GeneratorKind::MirrorBallSpots`)
- `crates/lumap-core/src/project/generators.rs` (`ALL`, `category`, `label`)
- `crates/lumap-core/src/looks.rs` (one `Look`, last of the Party group)
- `crates/lumap-core/src/looks_tests.rs` (59 to 60; its name in the list of looks that move with the music)
- `crates/lumap-core/src/project/tests.rs` (`GeneratorKind::ALL.len()`, 63 to 64)
- `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` (one new test)
- `todo/look-mirror-ball.md` (what is left)

No `SCHEMA_VERSION` bump: the kind is saved by name in snake case (`mirror_ball_spots`), and no old
file holds it. An older lumap cannot draw a file that does.

**Needed in a file this change does not touch.** The test
`the_look_generators_render_and_the_first_batch_kinds_do_not` in
`crates/lumap-sources/src/generator/looks.rs` fails for every look of the Library folder: it lists
the modules that draw looks elsewhere, and the folder is not on the list. Add once, after its
`seasonal` line:

    .or_else(|| super::super::library::render(kind, 1.0, c, [1.0; 4], quiet))

`cargo xtask check-docs` counts looks (59) and patterns (63) in the docs; both are one more now, and
`docs/terms.json` has no entry for this look.

## Tests written

`cargo nextest run -p lumap-sources generator::library::mirror_ball_spots` runs:

- `it_is_soft_spots_on_black_at_any_shape_and_never_white`: five shapes, with and without a beat;
  no byte over 203 with a white tint, more than 0.55 of the picture true black; tiny sizes do not panic
- `the_same_moment_is_the_same_picture_and_a_beat_only_swells_it`
- `a_spot_leaves_one_side_and_comes_back_at_the_other_after_one_turn`
- `a_spot_races_and_stretches_to_the_ends_and_gives_the_same_light`
- `the_rows_never_meet_and_no_row_is_over_full`
- `no_place_brightens_more_than_three_times_a_second_at_any_speed_or_on_any_beat`

`cargo nextest run -p lumap-app mirror_ball_spots_go_on_the_chosen_surface` runs
`mirror_ball_spots_go_on_the_chosen_surface_and_one_undo_takes_them_away`.

The tests that loop over every look, by reading:

- `flash_tests.rs`, `no_generator_flashes_more_than_three_times_a_second_at_any_speed`: should pass.
  A place is crossed by one row only, rows being further apart than a beam is wide. The fullest row
  has at most 18 mirrors and a turn lasts 7.2 s at speed 10, the fastest any look runs: 2.5 crossings
  a second, and four crossings take at least 1.12 s. A beat lifts a spot's light by at most 0.09 of
  full light, under the tenth that counts as a flash. No limiter, and no entry in `flashing.rs`.
- `wall_tests.rs`: `no_look_jumps_where_its_loop_comes_round` (the only wrap is behind the ball),
  and `a_scene_from_a_tall_photograph_is_drawn_tall` (it is square until told its place).
- `generator/mod.rs`: deterministic, animates, keeps tint and alpha, asked-for shape, silence, and
  `no_generator_costs_many_times_what_the_others_do` (about 30 small spots a frame).
- `helpers_tests.rs`: told nothing it draws as `render_live` does; it has no dial.
- `looks_tests.rs`, `project/tests.rs`: unique name, label equal to the look's name, the counts.
  `project/dial_tests.rs`: untouched, no dial. `flashing.rs`: no rate, so never held or warned about.
- `crates/lumap-render/tests/parity_all_content.rs`,
  `all_45_looks_render_end_to_end_through_source_set_and_scene`: lit at time 0.

## To check by hand in the app

- Library, Looks, Party: a tile "Mirror ball spots" that reads as spots on black, moving, with the
  music badge. One press puts it on the chosen surface; one undo takes it away.
- On a square, a wide wall, a door and a shelf: spots drift left to right, stretch and dim towards
  the ends, and fade out at the surface's edge with no hard cut.
- Speed 0.2, 1, 3 and 10. With a song: a small swell on each beat, no flash.
- `lumap render` at door, shelf and square shapes, looked at.
- Release build, 600 frames at 960x540: median, worst and first frame. Target 8 ms.

## To check on the real rig

- Does it pass for a real mirror ball from across the room? Is 72 seconds a turn too slow?
- Stand in it for a minute at speed 1 and at 3: comfortable as spots pass over the eyes?
- Is the swell on the beat visible at all? It is small on purpose.

## Least sure of

- Nothing was compiled. The lines most worth a compiler's eye: integer types left to inference in
  the tests (`f64::from(steps)`), and `pub(super)` items of `canvas` and `scratch` used two modules down.
- The black share of a very tall door (128 by 512): worked out by hand at about 0.7, asserted over 0.55.
- The Clippy pedantic lints, by eye only.
- The edges of a spot's box are bounded by a formula with a tenth to spare, not proved: a clipped
  rim would show as a straight edge on a stretched spot.
- A beat's swell starts at once, as `beat_hit` does. It is small enough not to be a flash, but it
  is a step and not a ramp.
- The look has no fade-in of its own when it is first put on: a cue's crossfade does that. A clock
  that fades from zero would leave its Library tile and a render at time 0 black.
- The ball is taken to be lit from straight below and to hang in front of the middle of the surface.
  Two surfaces that show it each get their own ball.
- Whether the demo show's Library tile is in reach of the new UI test's click, as its neighbours are.

## Left on the to-do

The ball itself; both on one clock, from where the ball sits; the dial for how many spots; the
colour that steps every fourth beat; the words an evening is searched by; the frame time measured; a
side by side with a film of a real ball. Also, for the docs crew: `docs/design/looks.md`,
`docs/terms.json`, the counts and `CHANGELOG.md` ("New look: Mirror ball spots").

Two things the to-do said that the code does not bear out:

- "With music the colour steps every fourth beat", built from "the beat count": a look is handed
  `AudioPulse`, which has no count of beats.
- The dial as part of the look alone: a look in the Library folder is not handed its dial, so it
  also needs an arm in `generator/helpers.rs`.

## Line for the looks page

**Mirror ball spots**: Soft spots of warm light that sweep slowly over a wall or a door, as if a
mirror ball were turning in front of it.
