---
id: dragging-a-surface-never-sticks
title: Dragging a surface follows the hand: no sticking to lines, no jump, sides can be dragged, a magnifier
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/handles.rs,crates/lumap-app/src/editor/handles_draw.rs,crates/lumap-app/src/editor/panels/steps/map_views.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. A body drag snaps each frame's movement, so a slow drag of under 8 screen points a frame is pulled back to the line for ever. A corner jumps up to 10 points to the pointer when grabbed. No side can be dragged, only corners. The pointer hides the corner being placed. Whole room hides handles where the scan read nothing, without a word. The button's tip does not say Alt frees the snap.

## Docs & ADRs to update
docs/map/surfaces.md if it is there
