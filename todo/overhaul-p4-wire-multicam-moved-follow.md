---
id: overhaul-p4-wire-multicam-moved-follow
title: Wire multi-camera move diagnosis and automatic Projector Follow / Redesign runtime
status: open
priority: 2
area: vision
files: [crates/lumap-app/src/editor/moved.rs, crates/lumap-app/src/editor/follow.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/follow_wizard.rs]
depends: [overhaul-p4-actioncam-multicam-sync]
added: 2026-12-12
---
Connect multi-camera move disambiguation and live projector-follow auto-refit / redesign into runtime.

What & Why:
- `moved.rs` wraps `classify_two_camera_move` (`Watch::diagnose_multicam_move`), yet `watch_camera()` (`moved.rs:147-184`) only inspects Main camera and never sets `Watch::multicam_cause`.
- `LiveState::follow_watch` (`live.rs:110`), `follow::evaluate_slide` (`follow.rs:129`), and `LiveState::moved_alert` are never triggered anywhere in production, leaving `follow_wizard.rs` completely unreachable outside unit tests.

Changes:
1. Update `moved.rs::watch_camera` to sample open `view_cameras()` alongside Main via `observe_camera()`, populate `Watch::multicam_cause`, and surface clear human diagnosis (`"Projector shifted"`, `"Side camera bumped"`, or `"Daylight changed"`).
2. Tick `live.follow_watch` during active ambient shows (`live.rs::tick_camera`), invoking `placed::Run` -> `follow::evaluate_slide()`: silently auto-refit 2-20px slides (`toast`), and set `LiveState::moved_alert` for >20px slides or dropped faces to trigger `follow_wizard.rs`.

Done looks like:
- Integration tests simulating a bumped main camera vs bumped projector across 2 camera streams and triggering automatic slide refit vs `follow_wizard` prompt.
