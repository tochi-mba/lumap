---
id: multicam-stereo-depth
title: A 3D room from two cameras and a projector
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/depth.rs]
depends: [multicam-merge, multicam-lens-from-scan]
added: 2026-12-08
---
Solve the camera-camera-projector geometry from the scan correspondences alone and triangulate a point per mapped pixel: real depth steps, room size, light wrapping round objects, virtual lights with shadows, a water level that fills the room. See docs/plans/multi-camera.md.
