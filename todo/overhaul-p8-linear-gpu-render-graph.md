---
id: overhaul-p8-linear-gpu-render-graph
title: Upgrade lumap-render to linear Rgba16Float single-composite graph with in-shader style/light/Focus/Beam
status: open
priority: 3
area: render
files: [crates/lumap-render/src/gpu.rs, crates/lumap-render/src/gpu_context.rs, crates/lumap-render/src/shaders/surface.wgsl, crates/lumap-render/src/shaders/post.wgsl, crates/lumap-render/src/focus/gpu.rs, crates/lumap-app/src/editor/room_canvas.rs, crates/lumap-app/src/editor/state/companion_view.rs]
depends: [overhaul-p1-headless-session-crate, overhaul-p4-wire-stereo-touch-beam]
added: 2026-12-12
---
Eliminate duplicate GPU rasterizations, gamma-space blend artifacts, and 200ms CPU Whole-Room / Companion render threads.

What & Why:
- Same scene is rasterized 2-3x on GPU across `"output:<out>"`, `"focus:preview:<out>"`, and `"focus:stage:<out>"` (`FocusBlur` runs 7 sequential render passes every frame even when static); `Rgba8Unorm` composite causes linear-light blend/unsharp/gain errors; `poll_shown` clones entire widget `Frame`s on CPU @ 60 Hz for `style_pack`/`room_light` breaking `Arc::ptr_eq` cache hits; `room_canvas.rs` & `companion_view.rs` spawn 200-500ms OS threads calling CPU `software::render_at`; `gpu.rs` has no LRU eviction for stale `OWN_SOURCE` / `overlay:*` textures.

Changes:
1. Render each projector Scene once per frame into a linear `Rgba16Float` composite target and share that texture across swapchains, canvas, Stage, Show mini-monitors, Whole-Room view, and Companion view, with LRU VRAM eviction & dirty-gated `FocusBlur` compute mips.
2. Move `style_pack` and `room_light` adaptation into `surface.wgsl` uniforms (zero CPU clones, restoring `Arc::ptr_eq` GPU hits) and bind side-camera `BeamMask` (`R8Unorm`) in `post.wgsl`.
3. Replace CPU `software::render_at` threads in `room_canvas.rs`, `companion_view.rs`, and `live_camera.rs` shadow expectation with fast 1-pass GPU shaders using uploaded `corr` LUTs.

Done looks like:
- `golden`, `parity_all_content`, and `room` GPU tests pass (`LUMAP_REQUIRE_GPU=1`), with `Scene` rasterized once per projector and LRU eviction verified.
