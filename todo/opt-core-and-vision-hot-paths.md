---
id: opt-core-and-vision-hot-paths
title: Optimize CueRunner, SafeMap, Mask/Blend LUTs, and allocation-free lumap-vision scan pipelines
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/cues.rs, crates/lumap-core/src/project/params.rs, crates/lumap-core/src/companion/safe_map.rs, crates/lumap-core/src/mask.rs, crates/lumap-core/src/blend.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/gaps.rs, crates/lumap-vision/src/snap.rs, crates/lumap-vision/src/trace.rs, crates/lumap-vision/src/doubt.rs, crates/lumap-vision/src/closeup.rs, crates/lumap-app/src/editor/vision.rs, crates/lumap-app/src/editor/scan/data.rs]
depends: []
added: 2026-12-10
---
Pre-compile CueRunner::Fade patches, build cues::capture directly, remove per-patch string/Vec allocations in params, use O(1) 2D summed-area tables and indexed surface names in SafeMap, skip Mask::edge_distance when feather <= 0, and compute separable EdgeBlend LUTs. In lumap-vision and scan pipelines, use stack arrays in Correspondence and gaps, remove dead corr.clone() and duplicate doubt tiles, add spatial grid lookup in SnapIndex::nearest, make Trace::new O(K), reuse Render/SpotTracker/Gray buffers, and avoid pixel buffer clones in scan PNG saves.
