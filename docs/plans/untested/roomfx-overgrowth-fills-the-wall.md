# roomfx-overgrowth-fills-the-wall: the vines spread, wither, and only then make room for new ones

**Written, not proved.** `vines.rs` was built and filmed once (below); the tests as they now
stand have not been compiled or run.

## Files changed

- `crates/lumap-vision/src/room_fx/vines.rs`: a segment's place is reused only once it has
  withered; growth slows as the free places run out; tips turn away from overgrown parts and new
  vines start where the plant is thin; time is `f64`.
- `crates/lumap-vision/src/room_fx/vines_tests.rs`
- `CHANGELOG.md`, `docs/design/room-effects.md` (the generated pages under `site/docs` need
  `cargo xtask docs`).

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-vision -E 'test(/room_fx::vines/)'`

- `the_wall_fills_and_then_breathes`: two minutes at intensity 0.75. Fails on the old code, which
  reused segments seconds old, had no old ages and covered a quarter of the wall.
- `at_full_strength_on_a_beat_nothing_is_taken_while_it_glows`: the same rule at full intensity
  with sound. Fails on the old code for the same reuse.
- `a_month_on_it_grows_as_it_did_at_first`: the clock set to 30 days. Fails with an `f32` clock,
  which cannot add a thirtieth of a second there.

Measurement, by hand (ages, coverage, ms a frame at 640x360, frames as PPM):
`LUMAP_VINES_DUMP=<folder> cargo test --release -p lumap-vision --lib measure_two -- --ignored --nocapture`

Seen so far: PPM frames an earlier run of that measurement left (written 14:59 to 15:00, after the
last edit of `vines.rs` at 14:55). Share of the 32-pixel squares outside the clutter with light in
them, counted from the frames by a script:

| | 10 s | 60 s | 120 s | 180 to 600 s |
|---|---|---|---|---|
| before | 23 % | 24 % | 25 % | not filmed |
| after | 35 % | 60 % | 64 % | 64 to 79 % |

By eye: before, one tangled patch by the shadow. After, vines over the door frame, shelf and most
of the wall, but as an open net with large dark gaps at 60 and 120 s. It spreads; it does not
cover the wall solidly.

## To check by hand in the app

- Design > Library > Room FX > Bioluminescent overgrowth, two minutes at the usual intensity:
  does it look full enough? If not, raise `SEGMENTS` or `CELL_MIN`, minding the frame time.
- Frame time at 640x360 with the plant full: no figure survives; the target is 8 ms.

## To check on the real rig

- Leave it on for a few hours: it goes on growing and withering.

## Least sure of

- The number bars in the tests: over 20 segments in each ten-second age band and over half the
  squares covered at 120 s (64 % in the frames, counted by light and not by segment ends), and,
  at full strength, over 1000 places reused and over half of `SEGMENTS` alive.
- `covered` in the tests and the full-strength test: never compiled.
- Up to 2200 segments are looked over every frame (`survey`): should be cheap, not timed.

## Left on the to-do

- Withering over about 2 s when the look is taken off (outside `vines.rs`).
- A new Library tile picture, if the present one shows the old look.
