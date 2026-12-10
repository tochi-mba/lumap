---
id: opt-scene-cache-focus-zoom-dedup
title: Cache tessellated warps, clamp focus zoom targets, and deduplicate preview and output scenes
status: open
priority: 1
area: render
files: [crates/lumap-render/src/scene.rs, crates/lumap-render/src/focus/gpu.rs, crates/lumap-core/src/geom.rs, crates/lumap-app/src/editor/focus_view.rs, crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/helpers.rs, crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-10
---
Cache tessellated Arc<WarpMesh> and source_quad homographies in Scene/MaskCache so GpuRenderer::mesh_buffers hits Arc::ptr_eq in O(1), and simplify Homography::unit_square_to. Clamp preview/focus offscreen targets to native output dimensions and device max_texture_dimension_2d, cache has_effect and max_blur_px, allocate only needed mip levels (skipping all downsample passes when blur is zero), and switch fullscreen passes to LoadOp::DontCare. Share per-frame Arc<Scene> builds across canvas, stage, and open projector windows without cloning entire Project trees.
