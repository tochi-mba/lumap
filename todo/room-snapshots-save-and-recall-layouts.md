---
id: room-snapshots-save-and-recall-layouts
title: Save the room you arranged by hand as an Ambient Atmosphere and recall it in one click
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/ambient.rs, crates/lumap-core/src/follower.rs, crates/lumap-session/src/state/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-18
---
Once a user arranges their room in Ambient Mode by dragging follower screens and pieces across walls ("Work mode" with notes on the desk wall, "Movie night" with warm low light, "Evening tidy" with hallway timers), they want to save and recall that live room state using the existing **Atmospheres** flow rather than learning a separate snapshot system.

The plan: Extend Ambient Atmospheres so custom saved Atmospheres also capture follower pins, piece placements, and wind-down state.

**What:**
1. Add optional custom saved **Atmosphere** presets in Ambient (`Project::ambient` via `#[serde(default)]`, keeping `SCHEMA_VERSION` unchanged and reusing existing `AmbientPreset` / `RuleAction::AmbientPreset` / phone remote Atmosphere controls with zero duplicate sources).
2. One-click **"Save room as Atmosphere"** captures whatever is currently on the walls (including pieces placed by the AI Companion), follower slot pins, and evening wind-down toggle under a plain name while preserving built-in day/sun triggers when active, and persists in both `.lumap.toml` and `ambient-room.toml`.
3. Recalling a custom Atmosphere updates Ambient state smoothly over a 300-500 ms crossfade as an undoable edit, usable from Ambient presets, day/time/sun rules, controller shortcuts, and the phone remote Room tab.

**Files:** `lumap-core/src/ambient.rs`, `lumap-core/src/follower.rs`, `lumap-session/src/state/ambient.rs`, `lumap-app/src/editor/panels/steps/ambient.rs`.

**Needs:** `follower-slots-and-zone-overrides`, `grab-and-snap-surfaces-by-hand-or-controller`.

**Done when:** Unit tests verify saving current room piece placements + follower pins + wind-down into a custom Ambient Atmosphere, undoable 400 ms crossfade recall, `.lumap.toml` `#[serde(default)]` round-trip, and rule/OSC/phone-remote recall via existing Atmosphere controls.
