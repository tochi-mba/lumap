---
id: ui-companion-canvas-and-disclosure
title: Interactive canvas dead-zone editing, avatar preview, and progressive disclosure for AI Companion
status: open
priority: 2
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/state/companion.rs]
depends: []
added: 2026-12-10
---
Pass &mut Editor to companion_ui::canvas_overlay so users can drag-to-draw, move, and resize dead zones and drag the companion home/target anchor directly on the canvas, plus inline rect/label/reason controls in the panel. Replace the unreachable Block surface {sid} button (hidden whenever a surface is selected) with an inline mapped-surface picker. Collapse or dim advanced sections when Companion is disabled, show a circular avatar thumbnail preview, clear the speech input after sending, and move the live Preview what your AI sees render off the synchronous egui draw pass. Done when dead zones and companion anchors are directly editable on canvas and the card scales cleanly between off and active states.
