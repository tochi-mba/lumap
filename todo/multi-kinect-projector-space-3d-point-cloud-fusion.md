---
id: multi-kinect-projector-space-3d-point-cloud-fusion
title: Auto-register multiple Kinects into one shared 3D room coordinate system via projector scans
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth_input.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-session/src/scan/multicam.rs, crates/lumap-app/src/editor/live_kinect.rs]
depends: [multi-kinect-simultaneous-enumeration-and-roles]
added: 2026-12-30
---

**What:** Automatically compute the rigid 3D transform (`SE(3)`, rotation + translation) between each Kinect's metric depth camera and a shared room coordinate frame by reusing existing projector structured-light scans (`ScanData::corr`), with no manual checkerboard or wand calibration.
**Why the user would notice:** Users place two Kinects anywhere that sees the projected wall, run their normal room scan once, and both depth clouds snap into exact alignment in room coordinates.
**How:**
- For each Kinect RGB+Depth sensor that participates in a scan, pair its `ScanData::corr` pixels with its metric depth (`mm`) sample to obtain corresponding 3D points across sensors sharing a projector footprint.
- Solve rigid `SE(3)` transforms robustly with RANSAC + Umeyama/Kabsch SVD and reject poor overlaps with plain-English guidance (ask the user to aim the sensors so more of the scanned wall overlaps).
- Store per-sensor extrinsic transforms and alignment residuals (in cm) inside the scan metadata so multi-Kinect rooms reload immediately without re-calibrating.
**UI/UX:** One-click registration after scanning with an alignment residual readout (for example "2 sensors aligned within 1.4 cm").
**Done when:** Synthetic two-sensor point-cloud tests with known `SE(3)` offset and outlier noise recover the transform within `< 1.5 cm` translation and `< 1.5 deg` rotation without checkerboards.
**Size:** large. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/several-cameras.md` -- automatic multi-Kinect 3D alignment via projector scans.
  - `docs/rig/camera.md` -- depth alignment accuracy readout.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Document the shared room coordinate frame and persistence format.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for two-Kinect projector-scan registration.
