---
id: usable-area-per-surface
title: Usable area per surface in /lab/state
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/scan/surface.rs, crates/lumap-app/src/editor/lab/images.rs]
depends: []
added: 2026-12-08
---
For each surface: the part outside the output's feathered border, its sharpness (`seen`
already has focus), and its brightness under the room's light now. Designers measured these
by hand (only the top 33 px of the box and a corner of the lamp lie outside the border).

Done: app tests, docs/lab.md.
