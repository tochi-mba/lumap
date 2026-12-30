---
id: camera-zoom-lens-switch-and-ptz-drift
title: Detect camera zoom changes, lens switches, and PTZ drift separately from bumps
status: open
priority: 2
area: camera
files: [crates/lumap-vision/src/shift.rs, crates/lumap-vision/src/shift_ecc.rs, crates/lumap-vision/src/second_cam_moved.rs, crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/realign/fit.rs, crates/lumap-session/src/eyes/trust.rs, crates/lumap-app/src/editor/moved.rs]
depends: []
added: 2026-12-30
---

**What:** Classify isotropic scale changes (optical/digital zoom or webcam auto-framing), lens switches (ultra-wide to main on phones or distortion jumps in `lens.rs`), and PTZ motor drift separately from tripod bumps in `moved.rs` and `second_cam_moved.rs`, and refuse naive `(dx, dy)` re-align when scale or distortion changed.
**Why the user would notice:** Center-stage auto-framing, accidental zoom wheel turns, phone lens switches, and PTZ creeping look like massive confusing shifts or silently break edge accuracy. Telling the user "Camera zoomed in by 12 percent" or "Lens changed" lets them turn zoom/auto-framing off instead of repeatedly re-aligning.
**How:**
- Decompose homography/similarity fits from `realign/fit.rs` and `shift_ecc.rs` into translation, rotation, isotropic scale, and residual radial error (cross-checked against `lens.rs`).
- Add distinct reason codes / plain-English messages in `moved.rs` and `eyes/trust.rs` for zoom change, lens/aspect switch, and progressive PTZ creep.
- Drop wall trust immediately when scale drifts past threshold (e.g. 2 percent) or distortion residual spikes, and hide the translation Re-align button in `Watch::can_realign()`.
- Offer quick recovery hints ("Turn off auto-framing or reset zoom", or "Scan again").
**Done when:** Unit tests distinguish 1.15x zoom, ultra-wide lens switch, slow PTZ drift, and pure pan/tilt bump with accurate plain-English status messages and fail-closed trust.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- explain disabling auto-framing/zoom and how lumap detects lens switches and PTZ drift.
