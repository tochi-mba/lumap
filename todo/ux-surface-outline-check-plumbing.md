---
id: ux-surface-outline-check-plumbing
title: Remove the outline-check action no button sets any more
status: open
priority: 3
area: canvas
files: [crates/lumap-app/src/editor/live_gamepad.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/panels/mod.rs]
depends: []
added: 2026-12-14
---
The Surface inspector's Check the outline button was merged into Check alignment, so nothing sets Actions::outline_check_surface now. Remove the field (panels/mod.rs), its handler in live_gamepad.rs (it submits LabRequest::OutlineCheck) and the helper surface_projector_outline in live_camera.rs if nothing else uses it. POST /lab/outline_check stays: scripts use it. Done when clippy is clean with the three gone and the lab's outline check still has its tests.
