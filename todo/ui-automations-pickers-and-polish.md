---
id: ui-automations-pickers-and-polish
title: Project-aware pickers, complete action creators, and relative timestamps in Automations builder
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/rules_ui.rs, crates/lumap-app/src/editor/panels/steps/watch.rs, crates/lumap-app/src/editor/state/rules.rs]
depends: []
added: 2026-12-10
---
Replace hand-typed ID textboxes for Cue, Surface, Camera Zone, Hand Gesture, Weekday, and OSC Param in rules_ui.rs with project-populated ComboBoxes (fixing the zone-1 vs zone default mismatch). Add + Lamp mode, + Set param, + Show surface, and + If show running creator buttons for already-supported variants. Move the 9 starter recipe chips into a collapsible Starter recipes drawer once rules exist, format last fired as relative time (e.g. 5s ago instead of raw uptime seconds), deduplicate rumble presets with lamp_ui.rs, and give watch.rs Camera learn its own OSC target selector while committing zone sensitivity on changed/lost_focus. Done when rules can be built without memorizing internal IDs.
