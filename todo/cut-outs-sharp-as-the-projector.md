---
id: cut-outs-sharp-as-the-projector
title: Cut-outs are as sharp as the projector
status: open
priority: 1
area: render
files: [crates/lumap-render/src/scene.rs, crates/lumap-render/src/gpu_draw.rs, crates/lumap-core/src/mask.rs, crates/lumap-render/src/gpu_cache.rs]
depends: []
added: 2026-12-15
---
Two studies found this on their own. The first plan is the one to build; the second adds the check
of the goldens.

The plan: Cut-outs as sharp as the projector.

What: Draw masks at the surface's real size in projector pixels, with exact coverage at the edge,
instead of 256 x 256.
Why: The faults listed at the end. Without it no lamp, round table or "wall minus the door" can
meet the goal, however good all the other stages are. Gain [worked out]: worst error on a
full-width surface from 3.7 px to under 0.1, and the soft step from 7.5 px to 1.
How:
1. Size: the longest side of the warped surface in output pixels, width and height apart, rounded
   up to a multiple of 64, between 64 and 2048. `MaskRaster` gets `width` and `height`.
2. Hard masks (no feather): for each row, take 4 lines through it, find where each polygon side
   crosses, add up the exact covered width per pixel. Cost follows the number of rows and
   crossings, not pixels times sides as today.
3. Feathered masks: the same distance rule as now, worked out only within the feather's width of
   the edge.
4. Multiply masks as now. While a mask is being dragged, use at most 512 and finish on release.
   2048 by 1152 is 2.4 MB a surface.
5. Both renderers read the same picture, as now. Sampling does not change.
Files: `crates/lumap-render/src/scene.rs` (better a new `mask_raster.rs`, as `scene.rs` has 784
lines), `gpu_draw.rs` (texture size), `crates/lumap-core/src/mask.rs` (crossings); golden pictures
with masks.
Needs: nothing. Every stage gains.
Risk and fallback: slow on a wall with 60 masked surfaces: cap the total at 64 MB and shrink the
largest first. Golden pictures change: regenerate and look at each one.
Done when: a test draws a mask side at 50 random places on a 1920 px surface and finds it within
0.1 px; `gpu_matches_software_oracle` is green. On the wall: the edge of a round cut-out shows no
steps.
Size: small. Value: 4. Sure: 5.

The faults:

- **Cut-outs are drawn too coarsely.** [code, then worked out] `crates/lumap-render/src/scene.rs`
  draws every mask into a 256 x 256 picture stretched over the surface (`MASK_RESOLUTION`). How
  far a mask's straight side can land from where it was put:

The plan: Cut-outs as sharp as the projector.

**What.** Masks drawn at the size they are shown.

**Why the user would notice.** Light stops at the door frame, not somewhere near it.

**How.** Give `MaskRaster::from_masks` a size: the surface's largest size in projector pixels,
rounded up to 64, between 256 and 2048 (one byte a dot, 2 to 4 MB for a full wall). Smooth the
edge over one projector pixel. Draw it again only when the mask or the size's step changes, and
use 256 while a corner is dragged. Both renderers read the same raster, so they stay equal.

**Files.** `crates/lumap-render/src/{scene,gpu_draw,gpu_cache}.rs`, mask goldens.

**Needs.** Nothing.

**Risk and fallback.** Goldens with masks change; look at them one by one.

**Done when.** A test cuts a diagonal on a full 1080p surface and finds the edge at most 2 pixels
wide.

**Size:** small. **Value:** 3. **Sure:** 5.

Stages 1 to 8, their order and who owns what are in docs/plans/one-scan.md. Marks: [code] read in
the source, [real] or [scan] measured on saved scans of one room with one phone and one projector,
[sim] a small simulation, [calc] worked out, [read] read in the paper, [docs] from the skill,
[found], [summary], [memory] and [guess] not checked. Check a [sim] or a [guess] before building
on it. Found on 2026-12-15.
