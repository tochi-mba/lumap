---
id: ui-canvas-views-and-overlays
title: Unify canvas view switcher, scope toolbar by step, and add Overlays menu with unreached and room-feature layers
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/room_canvas.rs, crates/lumap-app/src/editor/focus_view.rs, crates/lumap-app/src/editor/wall.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: []
added: 2026-12-10
---
Replace independent canvas.stage and canvas.room booleans with one 3-way view selector (Projector | Whole room | Stage) where clicking a projector tab returns to Projector view. Fix Whole room coordinate-space bugs in map.rs action_bar and content.rs canvas_drop. Gate Map-only tools (Find surfaces, Straight screen, Pick, Pin, Balance levels, Hands) to Step 2 in Projector view so Step 3 and Step 4 toolbars stop wrapping to 2-3 rows. Consolidate visual overlays into one Overlays popover with active count badge: Wall photo, Room preview, Focus map, Unreached shadows (rendering scan.unreached directly on canvas and replacing the leaked /lab/scan/<id>/unreached.png tooltip with a toggle button), Room features (outlining scan.features on canvas), Found surfaces, AI dead zones, and Grid. Add a non-overlapping on-canvas legend/status pill showing active overlays (including Room preview) and active tools, and move lumap-found-actions off the top-left readout collision. Done when every view mode is mutually exclusive and all scan diagnostics are toggleable with legends on canvas.
