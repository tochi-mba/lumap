# 0023: Creases and Steps Meet Exactly

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related todo / PR:** `creases-and-steps-meet-exactly`

## Context

When two flat faces of a scanned room touch (a room corner, a cabinet front and side, or a box in
front of a wall), fitting each face outline independently leaves small dark gaps or double-lit
seams between them. Earlier step detection in `crates/lumap-vision/src/depth.rs` also compared
local planes spaced 18 camera pixels apart, blurring step boundaries to 6 to 18 px without saying
which side stood closer to the projector.

Two design studies proposed solutions:
1. Classify every touching face pair from three-number relief planes (`k = a*u + b*v + c`) as one
   plane, a crease (exact plane intersection fused with the photo edge), or a step (consistent
   signed jump owned by the nearer face).
2. Extract folds from pairwise homographies `M = H1^-1 H2` and search steps strictly along the
   epipolar jump direction.

Per the task review, creases come from study 1 only (avoiding duplicate fold solvers), while
steps 4 and 5 of study 2 supply the epipolar jump search and jump sign.

## Decision

1. **Shared joins from three-number planes (`crates/lumap-vision/src/facets/joins.rs` and
   `crates/lumap-vision/src/room_model/creases.rs`).**
   - `classify_join` / `classify_and_solve_join` evaluate `k_a - k_b` scaled by `g` (projector
     pixels per unit relief) against combined 1-sigma plane doubt along the border.
   - Near-zero difference with shallow slope difference classifies as `OnePlane` / `SamePlane`.
   - Consistent non-zero jump exceeding `3 sigma` with one sign along the border classifies as
     `Step` owned by the nearer face (controlled by scan-wide `nearer_sign`).
   - Intersecting non-parallel planes classify as `Crease`, weighted with the photo edge
     (`PHOTO_EDGE_SIGMA_PX = 0.3`). When plane error exceeds `3.0 px` or disagrees with the photo
     edge by more than `3 sigma`, the join falls back to the photo line marked `"edge guessed"`
     with hint `"Drag it to the real edge."`.
   - `extract_joins` collects touching face borders directly from `Planes` (converting `spot`
     units to camera pixels before applying `MAX_GEOM_CREASE_PX` and mapping output endpoints back
     to raw camera coordinates).
   - `apply_shared_edge` writes bit-identical `p0` and `p1` coordinates to both touching face
     outlines so no gap or overlap is emitted.
2. **Three-crease corners.**
   - `solve_three_crease_corner` solves the least-squares intersection of three crease lines.
   - `solve_tri_corner` solves `m1 = m2 = m3` directly when all three plane equations are known.
3. **Steps along the jump direction and guard ownership.**
   - `find_step_along_jump` detects step breaks strictly along the sample's epipolar `jump_dir`,
     ignoring orthogonal noise jumps, and records `front_is_positive`.
   - `depth::from_joins` and `depth::step_owner_for_segment` project join-derived step ownership
     onto `depth::Steps` callers without breaking existing `Steps { spacing, size, jump }`
     struct literals.
   - `lumap_session::outline_surface::guard_with_joins` keeps the nearer face exact along a
     matched step and pulls in only the far face (falling back to `Steps::along` when no join
     matches).

## Alternatives Considered

- **Homography rank-1 fold extraction (`M = H1^-1 H2`):** rejected because three-number relief
  planes already enforce the shared two-view rule with fewer unknowns and provide direct 3x3
  covariance propagation for corner and crease error.
- **Forcing nearly parallel planes to intersect:** rejected because shallow slope differences
  amplify noise into multi-pixel or wild crease errors. Keeping the photo edge marked
  `"edge guessed"` is safer and honest.
- **Adding fields directly to `depth::Steps`:** avoided to keep existing struct literals across
  session and test modules compatible while join metadata is wired incrementally.

## Consequences

- Touching crease faces share bit-identical endpoints; nearer faces along a step are no longer
  pulled back blindly by `GUARD`.
- Unresolved joins surface `"edge guessed"` / `"Drag it to the real edge."` rather than silently
  snapping to bad geometry.
- **Remaining follow-up:** wire `extract_joins` into `ScanData::derive` and pass live `JoinStep`
  slices into `outline_surface::guard_with_joins` during surface creation; keep synced edge
  dragging in `Layers` scoped to `a-correction-teaches-the-rest`; verify on the physical rig with
  a plain white box in front of a white wall.
