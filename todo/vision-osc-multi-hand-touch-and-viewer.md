---
id: vision-osc-multi-hand-touch-and-viewer
title: Vision OSC sends every tracked hand, wall touches and viewer head position in one steady format
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/steps/osc_addresses.rs, crates/lumap-session/src/stage_kit/packs.rs, docs/interactive/game-mode.md]
depends: []
added: 2026-12-17
---
Today `crates/lumap-app/src/editor/live_camera.rs` only emits `seen.hands.first()` to `/lumap/hand/0`, silently dropping additional hands when two people play or someone uses both hands. Meanwhile there is no unified `/lumap/stage/touch/<id>` message for wall touches or `/lumap/stage/viewer/0` message for off-axis viewer head pose. Locking those schemas now keeps Unity/Spout games compatible whether tracking comes from a webcam, dual cameras, or a future depth bridge.

The plan: Standardize Vision OSC for multi-hand, wall-touch, and viewer head pose without breaking existing receivers.

**What:**
1. Emit `/lumap/hand/<n>` and `/lumap/stage/hand/<n>` for every tracked hand `n = 0..N` (capped safely at 12 hands / 6 people), keeping normalized 0..1 coordinates first and appending depth/confidence (`[x, y, pinch, seen, z_m, confidence]`, `z_m = 0.0` when 2D-only) so existing 3-float parsers continue reading cleanly.
2. Add `/lumap/stage/touch/<id>` (`[x, y, depth_m_or_strength, touching]`) as the shared contract populated identically by dwell-hold buttons, single-camera shadow touch, two-camera touch, or an external depth sensor bridge.
3. Add `/lumap/stage/viewer/0` (`[x, y, z, yaw, pitch, seen]`) reporting smoothed room/stage viewer eye position and orientation when tracked.
4. Document the full payload table in `osc_addresses.rs`, `crates/lumap-session/src/stage_kit/packs.rs`, and `docs/interactive/game-mode.md`.

**Files:** `lumap-app/src/editor/live_camera.rs`, `lumap-app/src/editor/panels/steps/osc_addresses.rs`, `lumap-session/src/stage_kit/packs.rs`, `docs/interactive/game-mode.md`.

**Needs:** Nothing new; keeps backwards compatibility with `/lumap/point/0`, `/lumap/hand/0`, `/lumap/stage/hand/0`, and `/lumap/zone/<id>`.

**Done when:** Unit tests verify multi-hand OSC emission (`0` and `1`), touch packet schema, viewer packet schema, backwards-compatible prefix floats, and `cargo run -p xtask -- check-docs` passes.
