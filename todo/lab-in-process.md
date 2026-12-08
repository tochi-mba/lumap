---
id: lab-in-process
title: The lab runs without its server: LabCore, in-process requests, vision routes, undo_to
status: open
priority: 1
area: lab
files: [crates/lumap-app/src/editor/lab/mod.rs, crates/lumap-control/src/lab/routes.rs]
depends: []
added: 2026-12-08
---
PR 1 of the assistant plan. LabCore always on LumapApp; submit(method, path, body) gives the same reply as HTTP; /lab/vision/to_projector and /lab/vision/snap; History::undo_to. Done: PR open, stacked on PR 29.
