---
id: camera-realign-homography-and-parallax-guard
title: Upgrade camera re-align from pure translation to homography with parallax veto
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/moved.rs, crates/lumap-vision/src/realign.rs, crates/lumap-vision/src/realign/fit.rs, crates/lumap-vision/src/realign/room_vote.rs, crates/lumap-vision/src/realign/warp.rs, crates/lumap-vision/src/shift.rs, crates/lumap-vision/src/shift_ecc.rs, crates/lumap-session/src/scan/fits.rs]
depends: []
added: 2026-12-30
---

**What:** Replace translation-only follow (`follow_camera(dx, dy)`) in `moved.rs` with full 8-DOF homography realignment backed by `realign::warp_correspondence` / `warp_projector_map`, gated by `room_vote::room_moved_with` and a parallax residual guard so pure rotations and bumps realign cleanly while literal camera translations onto 3D geometry refuse silent warping.
**Why the user would notice:** Today `Watch::can_realign()` only offers a 2D pixel shift `(dx, dy)` from `shift::estimate`. A slight yaw/pitch/roll twist of a tripod camera produces diverging motion across the frame that a single `(dx, dy)` leaves misaligned, while a sideways slide past a shelf or cabinet creates parallax that a homography cannot undo honestly.
**How:**
- Run `shift::ecc_homography_masked` on the background move worker in `moved.rs` when `shift::estimate` exceeds `MOVED` (2.0 px) or disagrees across quadrants.
- Check tile consensus via `realign/room_vote.rs` (`room_moved_with`) so a moved cabinet or person cannot spoof a camera bump when static wall tiles stay put.
- Measure residual dispersion after homography fit (and check `scan/fits.rs` plane boundaries): accept pure nodal rotation/tilt bumps via `realign/warp.rs` (`warp_correspondence`, `warp_projector_map`, `warp_room_model`), and reject high-residual parallax translations with a plain-English prompt to put the camera back or run a quick rescan.
- Keep `follow_camera` refusing unsafe states (`ProjectorMoved`, `DaylightChanged`, `MultipleCamerasMoved`, or aux camera moves).
**Done when:** Unit tests cover nodal pitch/yaw/roll recovery within 1 px across all four corners, cabinet-motion veto via `room_vote`, parallax translation rejection with honest status text, and no regression on pure translation shifts.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- explain when Re-align can fix a twisted camera vs when parallax requires moving it back or rescanning.
- `docs/rig/scan-details.md` -- document homography residual and tile-vote gates.
- Consider an ADR referencing `realign.rs` and `shift_ecc.rs` thresholds.
