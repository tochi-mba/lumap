---
id: opt-sources-pixel-loops-and-scenes
title: Optimize Canvas vector/blur loops, generator math, static JPEG pre-sampling, and Clock/Glow culling
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/status/canvas.rs, crates/lumap-sources/src/status/orb.rs, crates/lumap-sources/src/now_playing/render.rs, crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/illusions.rs, crates/lumap-sources/src/generator/scenes.rs, crates/lumap-sources/src/generator/scenes_odyssey.rs, crates/lumap-sources/src/timepiece.rs, crates/lumap-sources/src/notice_glow.rs, crates/lumap-sources/src/banner/paint.rs]
depends: []
added: 2026-12-10
---
Hoist Canvas::arc endpoints and tighten bounds, skip Canvas::rounded_outline interior, convert Canvas::blur to O(w*h) sliding-window with row-major passes, precompute orb surface_y, and cache NowPlaying text/art fits. Pre-compute 256x256 base/static mask caches for static-UV curated JPEG scenes with a gamma LUT in from_jpeg, replace particle Vecs with stack arrays, precompute Blocks/Windows/LilacChaser/Lattice tables and 1D strips, add per-stroke bounding boxes in ClockSource::draw, and use radial LUTs plus sin tables in NoticeGlow and Banner painting.
