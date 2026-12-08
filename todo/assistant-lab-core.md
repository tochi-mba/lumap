---
id: assistant-lab-core
title: Assistant: the lab runs without its server (LabCore, vision routes, undo_to)
status: open
priority: 1
area: assistant
files: [crates/lumap-app/src/editor/lab/mod.rs, crates/lumap-core/src/undo.rs]
depends: []
added: 2026-12-08
---
Assistant plan PR 1 (session lumap-the-lab-runs-witho). LabCore always present, in-process submit identical to HTTP, /lab/vision/to_projector and /lab/vision/snap, History::undo_to.
