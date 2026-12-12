---
id: overhaul-p5-ambient-studio-presets
title: Build Ambient Living-Room Studio workspace, smart presets, PieceLayer UI & room persistence
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/state/ambient.rs, crates/lumap-app/src/editor/state/ambient_room.rs, crates/lumap-app/src/editor/ambient_sound.rs, crates/lumap-core/src/project/ambient.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p1-stage-arbiter]
added: 2026-12-12
---
Transform Ambient setup from a 5-level buried drawer into a clean, spatial Living-Room Studio.

What & Why:
- Currently requires 13 fragmented concepts inside a 250px Step 4 sidebar; 5 conflicting on/off toggles; `apply_ambient_preset` overlaps 3 widgets onto 1 surface (`state/ambient.rs:615`), drops `piece.backdrop = true` (`:629`), writes `lightbar.rgb` instead of `ambient_lamp` (`:666`), no-ops silently in Show Mode (`:599`), and generates 7 undo steps; clicking ambient pieces on canvas selects underlying show surfaces; `ambient-room.toml` persistence (`state/ambient_room.rs:103`) is never called outside tests; `PieceLayer`, `piece.visible`, `piece.blend_mode`, custom multi-day-part spans, and `show_mode.rs` live ambient editing are missing; and no built-in ambient soundscapes ship with lumap.

Changes:
1. Build the dedicated `Ambient` Workspace with 1 clear 3-state room control (`On Now | Auto Between Shows | Off`), direct-manipulation Room Canvas (click selects ambient piece, drag widget onto sharp band creates zone, drag-drop sound/look), inline Piece Inspector exposing `visible`, `blend_mode`, `backdrop`, layer reorder, `PieceLayer`s, and a 24h multi-select Solar Day-Part strip.
2. Upgrade `apply_ambient_preset` into rich Atmosphere Scene Cards that auto-create non-overlapping sharp-band sub-zones on 1-surface rooms, set `backdrop = true`, sync `ambient_lamp` + StylePack + bundled synthesized soundscapes, work in Live Lock, and record 1 atomic undo step.
3. Persist & load `RoomAmbient` (`ambient-room.toml`) across `New`, `Open`, and app restarts, and expose presets + theme + brightness directly in `Perform` / `LIVE LOCK`.

Done looks like:
- Tests verifying 1-surface Atmosphere auto-layout creates non-overlapping zones with `backdrop = true`, clicking ambient pieces selects them, `ambient-room.toml` persists across `Pending::New` & reload, and presets work live.
