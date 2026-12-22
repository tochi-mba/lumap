# roomfx-clocks-and-raw-masks: room effects keep time for a month, and Shadow portals and Wave tank read a steadied mask of people

Written, not compiled and not run. The numbers in the tests come from a Python model of the same
sums (the noisy person, the mask, the water, the lamp's hum, the plasma), not from the Rust.

## Files changed

- `crates/lumap-vision/src/room_fx/steady_mask.rs` (new, offered through `fx_kit.rs`): `SteadyMask`.
- `fireflies.rs`, `ripples.rs`: the clock is an f64, wrapped on its turn before it becomes an f32. Fireflies wander in both axes, scaled by the square root of the frame rate.
- `portals.rs`: each plasma wave is wrapped on its own turn while still f64; the outline reads `SteadyMask`.
- `topography.rs`: the whole lines gone by are counted, so an index line keeps its number when the drift wraps.
- `light_kit.rs`, `nature.rs`: `Drive::real_dt`, real seconds since the last frame, so the mask follows people the same whatever the effect's speed. Set in `crates/lumap-session/src/room/light_fx.rs` and `room/nature.rs`.
- `crates/lumap-vision/examples/room_fx_bench.rs` (new): ms a frame of the four effects at 640 by 360.
- `CHANGELOG.md`, the to-do.

## Tests written (name, and the exact command that runs them)

`cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`

| Test | Fails without the change because |
|---|---|
| `after_thirty_days_they_circle_the_lantern_as_fast_as_at_ten_seconds` | an f32 clock at 30 days does not move by a frame, so the circle stands still |
| `wandering_is_the_same_in_a_second_at_any_frame_rate_and_goes_both_ways` | the spread halved at 60 a second, and was nothing down |
| `a_lamp_hums_twice_a_second_at_ten_seconds_and_after_thirty_days` | an f32 clock has stopped, so no swell |
| `someone_standing_still_in_a_noisy_camera_leaves_the_water_still` | read raw, the model has about 570 of energy in the water, against 35 with a clean camera |
| `the_plasma_moves_after_thirty_days_as_it_does_at_ten_seconds` | the f32 clock moves in quarter seconds, so most frames do not change |
| `the_outline_round_someone_standing_still_holds_steady_in_a_noisy_camera` | the raw outline changes by about 250 px a frame; steadied, about 1. Its later half fails if the mask goes by the effect's speed |
| `no_line_jumps_when_the_drift_wraps_and_a_month_on_they_climb_as_ever` | every index line passes its brightness to its neighbour at 12.5 s |
| `a_noisy_still_person_has_a_steady_outline`, `a_camera_slower_than_the_picture_is_steadied_too`, `it_follows_someone_in_and_out_within_a_fifth_of_a_second` | the helper is new |

The session crate's two lines: `cargo nextest run -p lumap-session --all-features -E 'test(/room::/)'`

Frame time, not measured (the target is 8 ms): `cargo run --release -p lumap-vision --example room_fx_bench`. For the times before, run the same file on commit `9d7bf6ec`.

## To check by hand in the app

- Shadow portals and Room wave tank with *Live camera reaction* on and the Simulated Wall's shadow: the outline follows the pointer with no lag that bothers you, at speed 0 as well.
- Relief contours for half a minute: no bright line jumps.

## To check on the real rig

- Stand still in the light with Shadow portals, then Room wave tank: the outline and the water settle. Walk out: the outline goes in about 0.15 s.
- A finger held in the light: a shadow one pixel wide in the source is dropped by the mask on purpose; check that a real finger still shows.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- `SteadyMask::settle_with`: the closures `row` and `column` borrow `self.raw` while `self.level` and `self.out.data` are written. Separate fields, so it should pass the borrow checker.
- The circling test's 0.15 rad/s of room: the flock pushes the 130 fireflies on the circle about, and this was not modelled.
- `someone_standing_still...` allows 1.3 times the clean camera's energy; the model gave 1.03.
- `no_line_jumps...` allows 8 of 255 a pixel; reasoned, not modelled.
- That the camera's noise is like the test's: independent from pixel to pixel and picture to picture. Noise that moves whole patches is steadied less.
- The cost of the mask at 640 by 360 on every frame of Shadow portals.

## Left on the to-do

- Overgrowth's (`vines.rs`) f32 clock: left out on purpose.
- Relief contours and Kintsugi still read the raw mask where a person brightens a line or melts a seam.
