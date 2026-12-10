---
id: ui-step4-show-reorg
title: Reorganize Step 4 Show right panel into tabs with collapsible cards, unified Room Lamp, and back breadcrumb
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/panels/steps/ambient.rs]
depends: []
added: 2026-12-10
---
Replace the 3000+ px stack of 11 permanently expanded cards in Step 4 right panel (where Automations and AI Companion are misfiled under Game) with 4 scannable sub-tabs (Show, Room, Interactive, Control) plus collapsible cards with live status pills. Add a Back to Show breadcrumb in inspectors.rs whenever a surface or source is selected from Step 4. Extract lamp_ui::controls from gamepad_ui.rs and merge it with ambient.rs ambient_lamp_row into one unified Room Lamp card showing active priority owner, ms/s units on flash sliders, and moving Stick deadzone under Gamepad. Rename Enable Game Mode to Enable Spout receiver, collapse the DS4 graphic when disconnected, and make record.rs compact/collapsible with a spinner during Finishing. Done when every Step 4 subsystem is reachable within one click without deep vertical scrolling.
