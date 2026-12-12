---
id: overhaul-p0-mask-uv-coords
title: Unify Mask::points in surface-local UV space across handles, realign, and glare
status: open
priority: 1
area: map
files: [crates/lumap-app/src/editor/handles.rs, crates/lumap-app/src/editor/scan/adopt.rs, crates/lumap-app/src/editor/lab/glare.rs, crates/lumap-core/src/mask.rs]
depends: []
added: 2026-12-12
---
Fix the 3-way coordinate space corruption between Mask storage/rendering and mask editing/realign/glare tools.

What & Why:
- `Mask::points` (`lumap-core/src/mask.rs:6`, `project/mod.rs:419`) is surface-local UV space `[0,1]^2` and is rasterized in surface UV space by `MaskRaster::from_masks` (`scene.rs:48-63`), `software.rs:121`, `surface.wgsl:41-42`, and `wall.rs:504-509,584-596`.
- However:
  1. `handles.rs:76-84,277-311,525-541` draws and writes `m.points` in normalized projector output space, causing orange cutout outlines/handles to float detached from non-full-screen surfaces.
  2. `scan/adopt.rs:91-95` runs projector-space `realign_point` directly on `m.points`, corrupting surface-local UV polygons when a scan realigns.
  3. `lab/glare.rs:174-205` pushes projector-space `norm_rect` directly into `s.masks` without unmapping through the surface warp.

Changes:
1. Update `handles.rs` to transform `Mask::points` from surface UV to screen space via `Surface::warp` (Quad homography or Bezier evaluation) when drawing/picking, and unmap screen drag points back to surface UV when editing.
2. Remove projector-space mutation of `m.points` in `scan/adopt.rs` (since UV masks follow `s.warp` automatically).
3. Update `lab/glare.rs::mask_glare_spot` to unmap `norm_rect` through the surface's warp into surface-local UV before appending the mask.

Done looks like:
- Unit/UI tests proving a cutout mask drawn/dragged on an off-center warped quad renders inside the quad, survives quad corner moves, survives `scan/adopt` realign, and glare masking lands on the exact spot.
