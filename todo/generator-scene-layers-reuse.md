---
id: generator-scene-layers-reuse
title: Reuse the per-frame light layers of the photographic scenes
status: open
priority: 3
area: perf
files: [crates/lumap-sources/src/generator/scenes.rs, crates/lumap-sources/src/generator/scenes_odyssey.rs, crates/lumap-sources/src/generator/scratch.rs]
depends: []
added: 2026-12-14
---
The kinetic column and the night sky now take their layers from generator/scratch.rs and give them back once the frame is drawn (Arc::clone into the closure, scratch::give_layer after shade/paint). The scenes still allocate a fresh c.layer() and Arc it every frame: embers and streaks in scenes.rs, bubbles, stars, paper and flies in scenes_odyssey.rs (about 0.5 to 1 MB a frame each while lit). Give each its layer back the same way. Done: the same frames (no golden changes) and a scratch::made() test showing no new layers after the first frame for each.
