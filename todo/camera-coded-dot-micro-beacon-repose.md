---
id: camera-coded-dot-micro-beacon-repose
title: Add coded-dot micro-beacon repose for fast post-bump recovery
status: open
priority: 2
area: camera
files: [crates/lumap-vision/src/realign.rs, crates/lumap-vision/src/realign/dots.rs, crates/lumap-vision/src/realign/warp.rs, crates/lumap-session/src/scan/guard_spots.rs, crates/lumap-session/src/scan/fits.rs, crates/lumap-app/src/editor/moved.rs]
depends: []
added: 2026-12-30
---

**What:** Extend the two-photo complementary dot check in `realign/dots.rs` (`dot_patterns`, `detect_dot_matches`, `select_guard_spots`) into a coded micro-beacon scheme that assigns each guard spot a distinct local signature so large bumps, rotations, or partial occlusions can recover exact correspondences without a full graycode rescan.
**Why the user would notice:** When a camera is knocked past `RealignSettings::reach_cam` or turned far enough that uncoded nearest-neighbor dot matching confuses adjacent spots, users currently have to re-run a full scan. Coded micro-beacons turn recovery into a brief two-to-four frame flash that re-locks the rig reliably.
**How:**
- Keep `guard_spots.rs` selecting matte, unclipped, spatially spread spots (including named face quotas via `select_guard_spots_with_gains`).
- Encode spot identity using balanced complementary spatial/temporal chips (same mid-level `background: 128` mean luma as `DotPatternConfig` so camera AE does not hunt).
- Require unique decoded IDs plus RANSAC/homography inlier consensus in `realign.rs` before feeding `warp_correspondence` and `warp_projector_map` in `realign/warp.rs`.
- Reject ambiguous, dim, or occluded captures cleanly without corrupting the stored scan.
**Done when:** Unit tests recover synthetic bumps beyond 80 px, 10-degree roll, and 40 percent spot occlusion with zero false ID swaps, while rejecting scrambled or unlit captures.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- document quick coded-dot re-lock after large bumps.
- `docs/rig/scan-details.md` -- describe complementary mean-luma coding and occlusion rejection.
