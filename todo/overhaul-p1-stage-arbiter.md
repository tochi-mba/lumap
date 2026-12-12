---
id: overhaul-p1-stage-arbiter
title: Implement StageArbiter FSM and remove transient play state from Project/Undo
status: open
priority: 1
area: arch
files: [crates/lumap-app/src/editor/helpers.rs, crates/lumap-app/src/editor/state/mod.rs, crates/lumap-app/src/editor/state/game.rs, crates/lumap-app/src/editor/state/ambient.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: [overhaul-p0-showmode-blackout-safety, overhaul-p0-perf-sources-thumbs]
added: 2026-12-12
---
Replace scattered precedence rules and ad-hoc `yield_stage_for_content` patches with a single authoritative `StageArbiter`.

What & Why:
- Currently `outputs.rs`, `helpers.rs`, `canvas.rs`, `shell.rs`, and `shortcuts.rs` each implement conflicting precedence chains; 6+ flows (Show ambient now, GO cues, Ambient widgets, Put light here, Inspector source dropdown, Companion toggle) never exit Game Mode; `companion_canvas.rs` paints ghosts while Game Mode hides Companion; and `project.game.enabled` pollutes `.lumap.toml` & Undo (`Ctrl+Z` after Snow resurrects broken Spout fallback).

Changes:
1. Introduce `StageArbiter` computing `StageState { owner: WallOwner, wall_held: bool, blackout: bool, reveal, companion_status, input_owner }` once per frame for Rendering, Outputs, Canvas, HUD pills, Shortcuts, and Remote.
2. Add OBS/Disguise-style `Hold Wall` (`wall_held: bool`) freezing the live projector snapshot while editing safely in the canvas with a clear `"Push to Wall"` action.
3. Move active Room Breaker / runtime play session state out of `Project` into runtime `StageArbiter` (keeping only persistent Spout/OSC/haptic defaults in `Project.game`) and route every mode-taking action through `stage.request_owner(...)` with an undoable mode-switch toast.
4. Expose `companion_status: SuppressedBy(&'static str)` so `companion_ui` and `companion_canvas` stay honest during Game Mode.

Done looks like:
- Multi-mode integration tests verifying Show <-> Ambient <-> Snow Settle <-> Room Breaker <-> Spout <-> Companion <-> Calibration transitions, zero Project dirtying/undo resurrection on Room Breaker, and `Hold Wall` snapshot isolation.
