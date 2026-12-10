---
id: opt-gpu-resource-reuse-and-masks
title: Reuse wgpu textures, buffers, and bind groups and use 1x1 white mask for unmasked draws
status: open
priority: 1
area: render
files: [crates/lumap-render/src/gpu.rs, crates/lumap-render/src/scene.rs, crates/lumap-render/src/focus/gpu.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-10
---
Eliminate per-frame wgpu::Buffer and BindGroup allocations by caching CachedDraw entries with generation tokens and writing uniform buffers only when changed. Update matching-dimension source and mask textures in place via queue.write_texture instead of device.create_texture. Switch SurfaceDraw::mask and MaskCache entries to Arc<MaskRaster> using a shared 1x1 white mask for unmasked surfaces and O(1) Arc::ptr_eq comparisons. Wire retain_sources/retain_targets cleanup across GpuRenderer, FocusBlur, and MaskCache on project switches and view/window closes.
