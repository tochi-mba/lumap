---
id: lens-in-align-and-drift
title: Straighten the camera's lens in the alignment and drift checks, and show wall lint in the Map inspector
status: open
priority: 3
area: vision
files: [crates/lumap-app/src/editor/scan/align/run.rs, crates/lumap-vision/src/realign.rs, crates/lumap-app/src/editor/panels/inspectors.rs]
depends: []
added: 2026-12-14
---
ScanData::lens() now feeds the wall plane fit, the found surfaces' stretch and Square to object (square_with_lens). Still bent: the alignment check (lumap-app editor/scan/align/run.rs fits its own walls) and the drift check (lumap_vision::realign::drift). Also from overhaul-p4-wire-lens-reorient-lint: the Go-live check runs wall_lint now (Editor::preflight_wall), the Map inspector's health lines do not; ScanData::unsure_areas() names where two cameras disagree but nothing schedules a closer pass there yet; and text_bands suggestions show for Ambient pieces only, not for a regular Clock, Notifications or Widget source placed in Step 3. Done: tests for each piece wired.
