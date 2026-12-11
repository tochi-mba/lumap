---
id: multicam-lens-from-scan
title: Find a camera's lens bend from its scan of a flat wall, no checkerboard
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/homography.rs, crates/lumap-vision/src/correspondence.rs]
depends: []
added: 2026-12-08
---
Wide action-camera lenses bend lines, which breaks homography features (outlines, shift.rs, wall fits). Projector rows on a flat wall must decode straight: fit radial distortion to make them so, keep it per camera in scan.toml, undistort before homographies. Per-pixel maps need no change. Done: a synthetic barrel-distorted scan is straightened within 0.5 px. See docs/plans/multi-camera.md.
