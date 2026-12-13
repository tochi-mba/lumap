---
id: wall-sim-gpu-compositor
title: Build real-time GPU Offline Wall Simulator compositor (optical blend, RoomOptics, Darkness/Daylight, Multi-Cam & DS4 glow)
status: open
priority: 1
area: render
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-render/src/lib.rs, crates/lumap-app/src/editor/focus_view.rs, crates/lumap-app/src/editor/room_canvas.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-13
---
Enable working on saved scanned rooms at 60 FPS with realistic optical wall simulation even when zero physical projectors are plugged in.

What & Why:
- When a saved show's projector is bound to a disconnected monitor (`outputs.rs:193-196`), no output window opens. Existing editor `canvas.rs` overlays `scan.photo` straight on top (washing colors out) and `room_canvas.rs` software-renders at 5 FPS over grayscale `scan.white`/`black`.
- `ScanData::load` (`data.rs:504`) discards full-color `camera.png` RGB pixels (`camera-space`). Caching it enables full-color GPU optical blending at 60 FPS across single-projector and multi-projector `Room Camera Space`.

Changes:
1. `ScanData` color camera cache (`crates/lumap-session/src/scan/data.rs`): cache a 960px max-width `camera_preview: Option<Arc<Rgba>>` from `camera.png` on load/derive (falling back gracefully to `self.white` grayscale when absent, plus optional `camera_rgb` for `AuxScanView`).
2. Create `crates/lumap-render/src/wall_sim.rs` + `crates/lumap-render/src/shaders/wall_sim.wgsl` (export from `lumap-render/src/lib.rs`):
   - Reuse `GpuRenderer::prepare("wallsim:<id>", ...)` and `FocusBlur` mip-pyramid (`focus.wgsl` 5-tap blur + cast shadows + washout).
   - Static per-scan GPU textures rebuilt only when `Arc::as_ptr(&scan)` or `SeenFrom` changes: `room_photo_tex` (`scan.photo` or `scan.camera_photo()`), `room_wb_tex` (`white`, `black`, `unreached` shadow transmission, `relief` height), and multi-projector `corr_uv_tex_i` (`Rg32Float` normalized projector `(u, v)` per camera pixel for `AllProjectors`, `MAX_SIM_PROJECTORS = 4`).
   - Physical optical fragment shader (`WallSimUniforms`):
     - Modes: `0 = SimulatedWall` (`bare_wall = albedo * (amb * 0.85 + 0.04) + vec3(amb * 0.08)` combined with reflected light `proj_sum * mix(vec3(0.28), albedo, 0.78) * projector_gain * (1 - wash * 0.45)` and soft highlight shoulder), `1 = RawProjector` (`proj_sum` over `#000000`), `2 = SplitWipeCompare` (interactive divider `split_x` / `split_vertical`).
     - Supports `ambient_level < 0.0` (`MeasuredFromScan` using `black` pixel floor) or custom `0.0..=1.0` (`0.0` midnight .. `1.0` daylight).
     - Adds **Virtual Controller Lightbar Optical Glow** (`ctrl_pos`, `ctrl_rgb`, `ctrl_intensity`) splashing softly onto the real wall photo (stronger at midnight, washed at daylight).
3. Add `wall_sim_gpu.retain_targets(...)` in `crates/lumap-app/src/editor/mod.rs:677-717` so `"wallsim:*"` GPU targets prune cleanly when closed.
4. Expose reusable `FocusBlur` mip-pyramid accessors in `focus_view.rs` and shared viewpoint helpers in `room_canvas.rs`.

Done looks like:
- Headless CPU reference parity tests in `crates/lumap-render/src/wall_sim.rs` prove Midnight (`0.0`) vs Daylight (`0.85`) contrast, `MeasuredFromScan` floor matching, `SplitWipeCompare` side separation, multi-projector additive overlap, `unreached` shadow blockage, and Virtual Controller lightbar glow spill.
- Zero per-frame GPU texture rebuilds when `ScanData` pointer and `SeenFrom` are unchanged, and `cargo test -p lumap-render -p lumap-session` passes.
