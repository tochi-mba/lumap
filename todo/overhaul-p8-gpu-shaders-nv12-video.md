---
id: overhaul-p8-gpu-shaders-nv12-video
title: Port procedural generators/overlays/RoomFX to WGSL and switch VideoSource to NV12 + async LRU Sequence
status: open
priority: 3
area: render
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/overlay.rs, crates/lumap-sources/src/room_edges.rs, crates/lumap-sources/src/video/mod.rs, crates/lumap-sources/src/sequence.rs, crates/lumap-render/src/gpu.rs]
depends: [overhaul-p8-linear-gpu-render-graph]
added: 2026-12-12
---
Move CPU per-pixel rendering off to WGSL shaders and cut video/sequence memory bandwidth by >60%.

What & Why:
- Procedural Looks (`256x256` CPU `f64` @ 60 Hz), 18+ `OnceLock` JPEG buffers permanently pinned in RAM, 8.3 MB bitmap calibration `Overlay`s, `RoomEdges` 30 Hz CPU waves, `Illusion`/`Pet` CPU raycasts, `RoomFX` physics (`640x360` CPU), `MASK_RESOLUTION=256` CPU polygon rasterization, and uncompressed 8.3 MB/frame RGBA `ffmpeg` stdout pipes + 2000-frame eager RAM loading in `SequenceSource` saturate CPU and RAM.

Changes:
1. Port Overlays, RoomEdges, 48 Procedural Generators/Looks, ShadowFill/Trace, 3D Illusions, Pet, and particle RoomFX (`Snow`/`Bounce`/`Marble`) to WGSL fragment/compute shaders (retaining `software.rs` as golden test oracle).
2. Switch `VideoSource` to async `ffprobe`, lazy `ffmpeg` open, `-pix_fmt nv12` pipe (62.5% less bandwidth) + GPU YUV->RGBA conversion, and async decoder reaper thread on seek/loop/drop.
3. Replace `SequenceSource` eager 2000-frame load with bounded async LRU frame cache (64 MB cap).

Done looks like:
- GPU vs software oracle parity tests pass, NV12 video decode & LRU sequence memory-cap tests pass, and native 4K procedural shaders render in < 0.5 ms GPU.
