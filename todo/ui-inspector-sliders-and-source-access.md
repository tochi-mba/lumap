---
id: ui-inspector-sliders-and-source-access
title: Fix broken drag-release sliders, unify source editing, and expose content settings from Surface Inspector
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/roomview.rs, crates/lumap-app/src/editor/panels/steps/now_playing.rs, crates/lumap-app/src/editor/panels/steps/status.rs]
depends: []
added: 2026-12-10
---
Fix the 7 sliders that discard or revert drags on release (playback/generator/sequence speeds in inspectors.rs, paint width/fade/speed in room.rs, light speed in roomview.rs, cut-out feather in map.rs) and stop per-frame undo flooding in now_playing.rs, status.rs, and ambient.rs using one shared live-drag plus single-undo-commit helper and one editor.edit_source_live helper (removing 5 duplicate OWN_SOURCE branches). Add an Edit content settings button (and inline Step 3 source controls) directly inside surface_panel Content section plus a Back to surface crumb in source_inspector. Allow editing TestPattern and Spout in source_inspector, align source_in_use(id) and danger_button, and move pins_section out from between Level and Blend. Done when all sliders commit cleanly with one undo step and every widget or source is configurable directly from its selected surface.
