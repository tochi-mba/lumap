---
id: companion-polygon-dead-zones
title: Companion dead zones as polygons: Block surface keeps out the surface's outline, not its box
status: open
priority: 3
area: companion
files: [crates/lumap-core/src/companion/vision.rs, crates/lumap-session/src/state/companion.rs]
depends: []
added: 2026-12-14
---
The safe map now tells surfaces by their true outline (SurfaceShape), but a DeadZone is still an [x, y, w, h] rect, so Block surface on a tilted quad or curved Bezier surface also blocks the bare wall round it. Give DeadZone an optional outline (serde default, no schema bump), fill it from companion_runtime::surface_shape in companion_block_surface, test it with a diamond surface like safe_map's surface_outlines test, and draw it on the canvas overlay.
