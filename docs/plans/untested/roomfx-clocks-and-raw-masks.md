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

## Second reading 2026-12-22

Read, not compiled and not run. The numbers below come from the second reader's own Python model of the Rust sums, not from the Rust.

Checked:
- Every caller of what changed, in all crates, examples and tests. The only full `Drive` literals are the two in `lumap-session` and both now give `real_dt` (`f64` in `light_fx.rs`, `f32` in `nature.rs`); all others end in `..Drive::default()` or `..Drive::quiet(..)`. `steer`, `find_live`, `people` and `capacities` have no caller outside their own file and tests.
- `settle_with`'s borrows: `raw` is a shared borrow of one field while `level` and `out` are written through `self`, which is allowed.
- The mask is worked out once a frame per source, not per pixel per effect: a room source runs one effect, and each has one mask at its own size. One pass with a sliding sum of three columns, nothing allocated; with nobody there, one look over the raw mask. The earlier to-do asked for one mask made in `room.rs`; this is one in each effect instead.
- `lumap-vision` stays pure: time comes in as an argument. Only the example reads a clock.
- `vines.rs` is not touched here.
- Flashing: a pixel of the mask needs about 0.14 s to join from empty or leave from full, so a person appearing lights their outline later than before but no more suddenly, and it can only change side less often than the camera's own mask did. The colours and brightness are unchanged. No test counts flashes, and a border pixel already near a threshold can turn faster than three times a second if the camera's mask does.

The two limits the writer had not modelled, both left as they were:
- Circling, 0.15 rad/s of room: the model gives 1.19 to 1.24 rad/s for eight seeds, at 10 s and at 30 days.
- Contours, 8 of 255: the model gives 2 at 6 s, 12.5 s and 30 days, 3 at 62.5 s, and 90 without the change.
- Also modelled: the lamp's hum 4 and 4; water energy 34.9 clean, 36.0 noisy, 573 read raw; plasma ratio 1.03, stillest frame 0.98.

Fixed:
- `steady_mask.rs`: the inner loop indexed `here[x]`, which clippy's `needless_range_loop` refuses.
- `room_fx_bench.rs`: `*` and `^` mixed without brackets, which clippy's `precedence` refuses.
- `Drive::real_step` is now `Drive::people_step`: the Tesla arcs branch adds a `real_step` that means something else (it stays slow when the effect is slow).
- Two test comments that claimed more than is so.

Not decided by reading:
- Merging with the Tesla arcs branch (`4b165805`) conflicts in `light_kit.rs` and `room/light_fx.rs`: it adds `pace` where this adds `real_dt`. Keep both fields and both methods.
- Relief contours, not caused by this change: where the ground is nearly flat at the foot of the relief, line 0 lights and goes out within some tens of milliseconds just before and after each wrap (every 12.5 s; up to 115 of 255 on about 130 px of the test's cone). Worth its own task if it shows on film.
- The mask's cost in milliseconds: run the bench.

To check on the real rig, as well as the above:
- A real camera's noise is not independent from pixel to pixel: its mask is smaller than the effect's picture, so one camera pixel covers several of ours, and compression and exposure move whole patches. In the model the outline changes by 0.9 px a frame with single-pixel noise, 4.5 with 4 px patches and 9.4 with those at 15 pictures a second (raw: 258, 241, 122). So expect calmer, not still. If it still fizzes, `SETTLE` is the number to raise, at the cost of lag.
- A finger or a thin arm at a distance: a shadow one pixel wide is dropped on purpose, and in the wave tank a pixel is a cell of the water, 2.7 px of a 640-wide picture. Check a real finger at the distance people stand.

For the lane, first:
1. `cargo clippy -p lumap-vision --all-targets --all-features -- -D warnings`
2. `cargo clippy -p lumap-session --all-targets --all-features -- -D warnings`
3. `cargo nextest run -p lumap-vision --all-features -E 'test(/room_fx/)'`
4. `cargo nextest run -p lumap-session --all-features -E 'test(/room::/)'`
5. `cargo run --release -p lumap-vision --example room_fx_bench`

Most likely to fail to compile: `SteadyMask::settle_with` (borrows, and clippy on its loops); the `frame` closure in `the_outline_round_someone_standing_still_holds_steady_in_a_noisy_camera` (`portals.rs`: it borrows `out`, which is used again after its last call); `examples/room_fx_bench.rs` (clippy).

## Proved 2026-12-22

Run on 2026-12-22 on the merged batch (copilot, overgrowth, draw-thread, docs, clocks):

- `cargo check --workspace --all-features --tests`: `Finished` in 8m 55s, no warning.
- `cargo clippy --workspace --all-features --all-targets -- -D warnings`: `Finished` in 2m 35s, exit 0.
- `cargo nextest run -p lumap-vision -p lumap-session -p lumap-core -p xtask --all-features --no-fail-fast`:
  `3507 tests run: 3490 passed (3 slow), 17 failed, 10 skipped`. 15 of the 17 are in CI's list of failures on the
  base; the other two were this batch's and are fixed (`prints`, `names_tests`).
- After those fixes: `cargo nextest run -p xtask --all-features`: `105 tests run: 105 passed`;
  `cargo xtask check-docs`: `docs agree with the code`; `cargo xtask check-site-docs`: `current (109 files)`.
- The build folder began as hard links to another worktree's, so the logs were checked: every lumap crate was
  compiled from this worktree, and the libraries the tests linked are not shared.

Fixed: `examples/room_fx_bench.rs` prints, so it is on the list in `xtask/src/prints.rs`, like the other benches.

Review: the clocks are `f64` and wrapped before they are cut, the mask allocates nothing once it runs, and the two
callers in `lumap-session` give real seconds. All ten new tests pass; by reading, those of the clocks, the wander, the
outline, the water and the contours fail on the old code, which was not run against them.

Not proved here: the bench was not run, so the mask's cost is unknown; no film, no camera, no rig.

### On CI, 2026-12-22

Run 51139162472 on `96ba870a` (branch `todos/lead-batch1`): *Format, clippy, docs*, *Website* and *Licences* pass.
Linux tests, all features: `6262 tests run: 6225 passed, 37 failed, 18 skipped`. The 37 names are the 37 that fail on
the base; none is new. Windows and macOS were not run.
