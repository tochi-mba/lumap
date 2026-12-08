---
id: lab-lint-route
title: POST a frame, get back what will look wrong on the wall
status: open
priority: 3
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs]
depends: [unreached-areas]
added: 2026-12-08
---
A route that takes a frame for a projector and answers: pixels in the feathered border,
pixels across occlusion gaps, caps on bright pale objects, hard straight edges that are not
real room edges (the scan has the edge map), and how thin lines are against the surface's
focus. A Pillow version exists in the rig session's lab-runs/shared/lint.py.

Done: route and app tests, docs/lab.md.
