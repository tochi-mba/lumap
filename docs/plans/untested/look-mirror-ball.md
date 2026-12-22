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

`crew5/base` already has the line `generator/looks.rs` needed for a look of the Library folder; it
comes with the lane's merge, and this branch alone fails that one test without it.

`cargo xtask check-docs` counts looks (59) and patterns (63) in the docs; both are one more now, and
`docs/terms.json` has no entry for this look.

## Tests written

`cargo nextest run -p lumap-sources generator::library::mirror_ball_spots` runs:

- `it_is_soft_spots_on_black_at_any_shape_and_never_white`: five shapes, in silence and in the loudest bar;
  no byte over 203 with a white tint, more than 0.55 of the picture true black; tiny sizes do not panic
- `the_same_moment_is_the_same_picture_and_loud_music_only_swells_it`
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
  a second, and four crossings take at least 1.12 s. The loudest bar lifts a spot's light by at most
  0.08 of full light, under the tenth that counts as a flash, and a beat does nothing. No limiter, and no entry in `flashing.rs`.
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
- Speed 0.2, 1, 3 and 10. With a song: a little brighter in loud bars, nothing on a beat.
- `lumap render` at door, shelf and square shapes, looked at.
- Release build, 600 frames at 960x540: median, worst and first frame. Target 8 ms.

## To check on the real rig

- Does it pass for a real mirror ball from across the room? Is 72 seconds a turn too slow?
- Stand in it for a minute at speed 1 and at 3: comfortable as spots pass over the eyes?
- Is the swell with loud bars visible at all? It is small on purpose.

## Least sure of

- Nothing was compiled. The lines most worth a compiler's eye: integer types left to inference in
  the tests (`f64::from(steps)`), and `pub(super)` items of `canvas` and `scratch` used two modules down.
- The black share of a very tall door (128 by 512): worked out by hand at about 0.7, asserted over 0.55.
- The Clippy pedantic lints, by eye only.
- The edges of a spot's box are bounded by a formula with a tenth to spare, not proved: a clipped
  rim would show as a straight edge on a stretched spot.
- The look has no fade-in of its own when it is first put on: a cue's crossfade does that. A clock
  that fades from zero would leave its Library tile and a render at time 0 black.
- The ball is taken to be lit from straight below and to hang in front of the middle of the surface.
  Two surfaces that show it each get their own ball.
- Whether the demo show's Library tile is in reach of the new UI test's click, as its neighbours are.

## Left on the to-do

The ball itself; both on one clock, from where the ball sits; the dial for how many spots; the
colour that steps every fourth beat; the words an evening is searched by; the frame time measured; a
side by side with a film of a real ball; an answer to a single beat that is a slow rise. Also, for the docs crew: `docs/design/looks.md`,
`docs/terms.json`, the counts and `CHANGELOG.md` ("New look: Mirror ball spots").

Two things the to-do said that the code does not bear out:

- "With music the colour steps every fourth beat", built from "the beat count": a look is handed
  `AudioPulse`, which has no count of beats.
- The dial as part of the look alone: a look in the Library folder is not handed its dial, so it
  also needs an arm in `generator/helpers.rs`.

## Line for the looks page

**Mirror ball spots**: Soft spots of warm light that sweep slowly over a wall or a door, as if a
mirror ball were turning in front of it.

## Second reading

Read 2026-12-22 by an agent that did not write it. Still not built or run. The sums were redone from
the constants, with a copy of the drawing's arithmetic in a Python script (not kept) that drew the
pictures the tests ask for and counted rises with the tests' own rules. That is a check of the sums,
not of the Rust.

**Changed.** `mirror_ball_spots.rs`: the step on each beat is gone (`FLARE` times `beat_hit` in
`draw`); the look now follows `pulse.bass`, how loud the last bar has been (`SWELL`). Alone the step
stayed under the tenth `flash_tests.rs` counts (0.080 of full light with a white tint), but it is an
instant rise up to three times a second, on top of the crossings; and with Add blend over a dim
picture it passes the tenth (0.103). The tests now assert that a beat changes no pixel, and the rise
count hears a song whose bars go from silent to loudest. This file and the to-do say the same.

**The four checks.**

1. FLASH: speed is clamped to 10 either way (`safe_speed`, `FASTEST` in `flashing.rs`, applied in
   `GeneratorSource::new` and `configure`; the address stops at 0 to 10). A row has 6 to 17 mirrors
   at the shapes a show draws (18 at the very most), a turn lasts 7.2 s: 2.4 crossings a second
   (2.5 at 18), and four take at least 1.19 s (1.12), so never more than three in a second. Rows are
   one step apart in elevation and a beam reaches 0.42 of a step to each side, so directions of two
   rows are never within one beam of the same place: neighbouring rows add no crossing. A swell of
   0.08 cannot make a counted rise inside one crossing. The copy counted 3 a second at speed 10 and
   -10, 1 at speeds 1 and 3, and 7 at speed 30 (the test asks for more than 3). By the counting of
   `flash_tests.rs` the worst quarter of the picture is at 0 on its 32 by 32 picture (2 on a tall one).
2. WHITE: 0.79 of 255 is 201 with a white tint in the loudest bar, and no light adds up between
   spots. Screen over black leaves 201; over a picture below it, Screen is brighter than either, as
   for every look. Two thirds or more of the picture is black at every shape tried. Asserted.
3. EASING: a spot has a soft rim, the edge of the surface fades it in and out, and the wrap is behind
   the ball. A turn later is the same picture to the byte. Being put on is a cue's crossfade.
4. LOOPS: read against `flash_tests`, `wall_tests`, `generator/mod.rs`, `helpers_tests`, `looks.rs`,
   `parity_all_content`, core's `looks_tests` and `project/tests`. It should meet each; `looks.rs`
   needs the line already in `crew5/base`.

**Also checked.** The spot's box is a true bound: at five shapes and every lean, the lit part used at
most 0.909 of it (1 in 1.1), so no rim is cut. `f64::from(steps)` falls back to `i32`, which converts.
`pub(super)` in `canvas.rs` and `scratch.rs` means all of `generator`, `library/` included, and so
does the private `hash`. No `match` over `GeneratorKind` without a `_` arm was missed. The list in
core's `looks_tests.rs` is in `LOOKS` order. The UI test is its neighbours' steps with their helpers.

**A build is most likely to reject:** a Clippy pedantic lint in the tests; `check-docs`, which counts
looks. The cost of a frame is not measured.

**Left to know.** For a song lumap has listened to, a bar's loudness changes at the bar line in
one step (`SongBeat::energy_at`), so the swell can be a small step (0.08 of full light at most) once a
bar; for any other sound it is smoothed over about two seconds. The top speed sits just under the limit (three crossings in some seconds), so more
mirrors in a row or a shorter `TURN` breaks it, and `the_rows_never_meet_and_no_row_is_over_full` says
so. Two surfaces with this look laid over each other would double the crossings; nothing stops that.

Verdict: ready for the proving lane.

## Proving

2026-12-22, by the proving lane, with six other looks on `crew5/integration-1`. It compiled and passed
clippy as it came; nothing in the look was changed.

```
$ cargo nextest run -p lumap-sources generator::library::mirror_ball_spots
Summary [   0.398s] 6 tests run: 6 passed, 1133 skipped
$ cargo nextest run -p lumap-app mirror_ball_spots_go
Summary [   0.738s] 1 test run: 1 passed, 1320 skipped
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
- Cost: 0.80 ms a frame in `generator_costs`, in the test build and not a release build (the
  others: 0.00 to 7.59 ms).
- Drag: no dial, so no drag to test.
- Not done: nobody has looked at its picture, on a screen or on the rig.
