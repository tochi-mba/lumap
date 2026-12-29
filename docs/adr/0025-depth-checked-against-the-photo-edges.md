# 0025: Check two-scan room depth against straight edges in the photo

- **Status:** Accepted
- **Date:** 2026-12-29
- **Related todo / PR:** `depth-checked-against-the-photo-edges`

## Context

The two-scan stereo solver (`crates/lumap-vision/src/stereo_pose.rs`) accepts a pose using
reprojection error, parameter uncertainty, and positive depths in front of both cameras. A
wrong solution can still pass all three internal checks and silently tilt a wall. An external
check is needed that compares each solved 3D face against the straight edges visible in the
camera photo, without inventing errors on featureless walls.

## Decision

1. **Reuse ADR 0001 directions (`crates/lumap-vision/src/stereo_edge_check.rs`):**
   - Mounted as `stereo_pose::edge_check` (superseding the unused standalone prototype
     `depth_edge_check.rs`).
   - Extracts straight lines over 40 px with `calib::directions::extract_straight_lines`,
     solves room `up` with `find_room_up`, and solves each face's horizontal `level` ray with
     `find_face_level_from_lines`.
2. **Three-degree rule and `NotChecked` fallback:**
   - Fits up to 6 flat 3D faces from the stereo room cloud via deterministic RANSAC and TLS
     covariance refinement, flipping normals from world axes (`y` up) to camera axes (`y` down)
     so rolled cameras stay accurate.
   - Measures the departure from perpendicular (`asin(|dot(n_cam, level)|)`) on each face. Any
     checked face exceeding `MAX_EDGE_ANGLE_DEG` (`ORTHO_TOL_DEG = 3.0` degrees) refuses the
     room with `NotKnown::EdgesDisagree`.
   - Faces without usable long straight lines report `FaceEdgeStatus::NotChecked`, never
     `Disagreed`, so bare flat walls are never falsely refused.
   - Cloud indexing uses bounds-checked `.get(...)` so truncated clouds return `NotChecked`
     instead of panicking.
3. **Wire every two-scan path (`crates/lumap-session/src/scan/room3d.rs`):**
   - Both `ScanData::work_out_room` (multi-camera scans) and `from_maps_with_photo` (used by
     walkaround `room_depth` in `walkaround_ui.rs`) route through the shared
     `check_edges_with_photo` helper.
   - A refused room falls back to the single-scan projective upgrade path or flat shapes.
4. **Plain-English scan-sheet message (`crates/lumap-app/src/editor/panels/scan/done_facts.rs`):**
   - When `ScanData::room3d_answer()` is `Room3d::NotKnown(NotKnown::EdgesDisagree)`, the scan
     results facts column displays `EDGES_DISAGREE_COPY` with accessible label text (never
     colour-only): `"Depth not sure: the walls did not line up with the edges in the photo.
     Shapes are kept flat. Scan again from another spot for depth."`

## Alternatives Considered

- **Reprojection-error gating only:** rejected because degenerate poses can fit pixel pairs
  tightly while tilting planes by more than 3 degrees.
- **Refusing rooms when no lines are found:** rejected because blank painted walls are common
  and have no edge evidence to contradict the scan.

## Consequences

- Both multi-camera and walkaround two-scan depth answers are externally checked against the
  photo's straight edges before being trusted.
- Physical rig verification with a real tilted wall remains a follow-up check.
