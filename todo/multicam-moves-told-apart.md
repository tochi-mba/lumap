---
id: multicam-moves-told-apart
title: Two cameras tell a moved projector from a moved camera for certain
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/placed.rs, crates/lumap-app/src/editor/moved.rs]
depends: [multicam-scan]
added: 2026-12-08
---
Projection shifted alike in both cameras: the projector moved. In one only: that camera moved, rescan only it. Neither, light changed: daylight. Used by the projector check, drift and the live moved sentence. Done: tests for all three. See docs/plans/multi-camera.md.
