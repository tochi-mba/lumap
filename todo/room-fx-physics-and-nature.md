---
id: room-fx-physics-and-nature
title: Implement 4 physics/organic Next-Gen Room FX (Waterfall, ShadowVines, AcousticRipples, Fireflies)
status: open
priority: 2
area: render
files: [crates/lumap-core/src/project/camera.rs, crates/lumap-vision/src/lib.rs, crates/lumap-vision/src/paint/light.rs, crates/lumap-session/src/room.rs]
depends: [room-fx-fields-and-signals]
added: 2026-12-13
---
Build 4 physically grounded, pure-black, `< 6 ms/frame` Room-Aware FX in `crates/lumap-vision/src/room_fx/` exploiting `RoomFields` + `LiveSignals`.

What & Why:
- Give lumap signature physical/nature projection mapping effects that interact directly with real scanned furniture ledges, 3D relief heights, cast-shadow voids, music beats, hands, and controllers.

Changes:
1. Add `Waterfall`, `ShadowVines`, `AcousticRipples`, and `Fireflies` variants to `RoomEffect` (`camera.rs`) and implement under `crates/lumap-vision/src/room_fx/`:
   - `Waterfall` ("Cascade & Pool"): 1D shallow-water diffusive reservoirs on every scanned `Ledge`/`Lip` with Torricelli cliff-edge spilling (`v ~ sqrt(2*g*h)`) and 2,200 droplets deflecting off shoulders/hands/controller fountain + foam beat surges.
   - `ShadowVines` ("Bioluminescent Overgrowth"): bounded botanical graph (`280` tips / `2,200` segs) sprouting from `unreached.occluder_edges` & `Corner`s, steering along `edge_grad`, avoiding `Clutter`, blooming on beats, and scattering pollen spores on hand/shadow brush.
   - `AcousticRipples` ("Room Wave Tank"): CFL-stable `240x135` 2D FDTD wave PDE reflecting off `edges`/`Ledge`s, refracting (`c(x,y)`) over protruding `relief`, absorbing via sponge layer in `unreached_mask`, pulsing from controller subwoofer & shadows, rendering transparent outside wave peaks.
   - `Fireflies` ("Perching Firefly Swarm"): `260` spatially-hashed Boids perching along top rails of `Ledge`/`Lip`/`Corner`s (attracted to `darkness_pref`) with Kuramoto coupled phase-sync pulsing, controller lantern orbiting, and hand/shadow scatter bursts.
2. Wire all 4 cleanly into `crates/lumap-session/src/room.rs` (`apply_clutter_mask` + `intensity` + `audio_react`), staying strictly `< 6 ms/frame` at `640x360` with zero heap churn in steady state.

Done looks like:
- Deterministic simulation tests verify `Waterfall` pools & spills off horizontal ledges, `ShadowVines` seeds inside `unreached_edges` & steers cleanly away from `Clutter`, `AcousticRipples` remains bounded & reflects off barriers / damps inside shadow zones, `Fireflies` converges toward Kuramoto phase sync on ledges and scatters on shadow overlap, and per-frame budget stays fast.
