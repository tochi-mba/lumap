---
id: roomfx-clocks-and-raw-masks
title: Room effects: Overgrowth's clock runs out after days, and two more effects read the raw camera mask
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-vision/src/room_fx/kintsugi.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects). Written, not yet built or run (docs/plans/untested/roomfx-clocks-and-raw-masks.md): Fireflies, Wave tank and Shadow portals keep time over a month, Relief contours' lines do not jump when the drift wraps, fireflies wander both ways at any frame rate, and Shadow portals and Wave tank read people through `SteadyMask` (`crates/lumap-vision/src/room_fx/steady_mask.rs`, offered by `fx_kit.rs`).

## What is left

- Vines (Bioluminescent overgrowth, `vines.rs`): `time` is an f32 that adds up frame by frame, so it runs fast from about 6 days and stops from about 12. `born` and `bloom_at` are read against it, so they must change with it: keep all three in f64 and take the difference before it becomes an f32. (The branch of `roomfx-overgrowth-fills-the-wall` already does this: once it is merged, only its 30-day test is left here, if it has none.)
- Relief contours (`topography.rs`, lines raised where someone stands) and Kintsugi (`kintsugi.rs`, a hand melts a seam) still read the camera's own mask, so their pixels along a still person's border can come and go with its noise. Found from the code, not seen on film. Give each a `SteadyMask`, followed over `drive.people_step()` (real seconds, not the effect's); `Topography::render` takes `&self` today and would have to take `&mut self`.

## Done looks like

- A test in `vines_tests.rs` sets the clock to 30 days and finds growth, blooms and pollen moving in a second as they do at 10 seconds.
- A test each for Relief contours and Kintsugi feeds `steady_mask::noisy_person` and finds the picture along the border steady (`portals.rs` has the pattern).
- Frame time before and after, inside 8 ms: `cargo run --release -p lumap-vision --example room_fx_bench`.

## UI/UX

No new control and no new words. Nothing changes in a saved show. CHANGELOG line under Fixed.

## Docs & ADRs to update

- None expected: internal, with a CHANGELOG line.

Note (2026-12-22, worktree-agent-acd4528e44497b3b2): Written 2026-12-22, not built or run: see docs/plans/untested/roomfx-clocks-and-raw-masks.md

Note (2026-12-22, prove): Proved: tests pass, reviewed. Overgrowth's f64 clock and its 30-day test are in with roomfx-overgrowth-fills-the-wall, so that part is done. Also left, from the second reading: run room_fx_bench for the mask's cost; Relief contours' line 0 lights and goes out within tens of milliseconds round each wrap (12.5 s) where the ground is nearly flat, look on film; no test counts flashes on the steadied border; on the rig, whether a real camera's blocky noise still fizzes (raise SETTLE) and whether a finger still shows.
