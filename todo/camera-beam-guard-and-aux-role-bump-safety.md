---
id: camera-beam-guard-and-aux-role-bump-safety
title: Enforce beam-guard D1 safety when main or auxiliary cameras are bumped
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/beams.rs, crates/lumap-app/src/editor/moved.rs, crates/lumap-vision/src/beam_main_watch.rs, crates/lumap-vision/src/second_camera_handover.rs, crates/lumap-session/src/eyes/handover.rs, crates/lumap-session/src/eyes/trust.rs]
depends: []
added: 2026-12-30
---

**What:** Wire bump/untrust events from `moved.rs` and `eyes/trust.rs` directly into `beams.rs`, `beam_main_watch.rs`, and `eyes/handover.rs` so a bumped beam-guarding camera always fails dim (safety rule D1) and is never silently stolen for hand tracking if borrowing it leaves the beam unguarded.
**Why the user would notice:** Safety rule D1 keeps bright projector beams from hitting people's eyes when a camera cannot verify the beam path. Right now `moved.rs` hands over to a `SecondView` backup camera for hands without checking `guards_beam` / `sharing_stops_guard` through `SessionHandover`, and a bumped aux beam watcher needs guaranteed dim fallback.
**How:**
- Route live-show backup selection in `moved.rs` through `SessionHandover` (`eyes/handover.rs` / `second_camera_handover.rs`), passing `guards_beam` and `sharing_stops_guard` from each camera slot's `beam_dimming` flag.
- In `beams.rs` and `beam_main_watch.rs`, treat `untrusted(camera)` and `PoseState::LostMatch | MovedFar | TooDimToConfirm` as fail-closed dim (keep beam raster darkened until a trusted camera or put-back confirms the path).
- When no eligible backup camera exists, set `stay_dim: true` in `HandoverPillInfo` so the UI clearly explains why the beam stayed dimmed.
**Done when:** Unit tests verify a bumped beam-guard camera dims the beam immediately, a backup beam guard is never stolen if doing so stops guarding, and a healthy non-guarding `SecondView` takes over smoothly.
**Size:** medium. **Value:** 5. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- clarify beam-guard priority and fail-dim behavior on bumps.
- `docs/rig/safety.md` (or relevant safety doc if present) -- document D1 handover rules.
