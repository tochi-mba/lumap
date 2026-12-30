---
id: camera-kinect-drift-and-6dof-auto-repose
title: Detect Kinect tilt/mount drift and auto-repose using metric depth planes
status: open
priority: 2
area: camera
files: [crates/lumap-vision/src/metric_depth.rs, crates/lumap-vision/src/realign.rs, crates/lumap-vision/src/second_cam_moved.rs, crates/lumap-app/src/editor/live_kinect.rs, crates/lumap-app/src/editor/moved.rs, crates/lumap-sources/src/live_input/kinect.rs, crates/lumap-session/src/eyes/trust.rs]
depends: []
added: 2026-12-30
---

**What:** Use Kinect metric depth planes from `metric_depth.rs` (plus tilt-motor state tracked in `live_kinect.rs` and `kinect.rs`) to detect sensor drift or physical knocks in dark rooms where RGB edge matching fails, and compute a 6-DOF plane-to-plane repose estimate before trusting depth silhouettes or hand pointers again.
**Why the user would notice:** In a dark room a Kinect RGB sensor sees almost nothing, so `NudgeTracker` in `eyes/trust.rs` falls into `PoseState::TooDimToConfirm`. Meanwhile the IR depth map still sees crisp room walls, floors, and corners in millimetres, letting lumap notice a bumped Kinect immediately and re-lock its pose honestly.
**How:**
- Snapshot dominant wall/floor planes and corner anchors in `metric_depth.rs` after a scan completes.
- On periodic low-rate checks from `live_kinect.rs`, compare live metric planes (normals + distance in mm) against the scan baseline; flag drift immediately whenever a `TILT` command changes angle or plane normals/offsets shift past tolerance.
- Solve a constrained rigid repose (rotation + translation) only when 3 non-coplanar planes or validated depth features agree; otherwise mark the sensor untrusted in `NudgeTracker` / `second_cam_moved.rs` until put back or rescanned.
- Never silently move projector warps on low-confidence or single-wall depth fits (wall-only scenes have sliding degeneracy).
**Done when:** Unit tests verify dark-room bump detection from depth planes alone, tilt-change invalidation, exact 6-DOF repose on a synthetic 3-plane room, and refusal on degenerate single-wall scenes.
**Size:** large. **Value:** 4. **Sure:** 3.

## Docs & ADRs to update

- `docs/rig/camera.md` -- note dark-room Kinect drift detection and tilt invalidation.
- `docs/rig/scan.md` -- document metric plane baselines stored with Kinect-assisted scans.
