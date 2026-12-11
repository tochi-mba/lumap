---
id: multicam-touch
title: Touch a surface: two views say whether a hand touches or hovers
status: open
priority: 3
area: camera
files: [crates/lumap-vision/src/hands.rs]
depends: [multicam-merge]
added: 2026-12-08
---
With a hand seen from two cameras its distance from the surface is known; touching the box starts a cue, hovering does not. See docs/plans/multi-camera.md.
