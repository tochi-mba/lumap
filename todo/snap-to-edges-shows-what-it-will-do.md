---
id: snap-to-edges-shows-what-it-will-do
title: Snap to edges shows what it will do before it does it
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/canvas_menu.rs]
depends: []
added: 2026-12-22
---
Left by the rewrite of 2026-12-22: no preview of the sides that would move, and no result on the single-surface card. On the owner's tuned scan the new rule mostly leaves sides alone because rival edges lie 10 to 20 projector pixels apart; a real room must show whether that is too careful.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is wanted

*Snap to edges* moves a four-corner surface's sides onto edges the scan found. Since the rewrite of 2026-12-22 a person presses it and cannot see beforehand which sides will move, and on the single-surface card nothing says afterwards what happened. On the owner's tuned scan the new rule mostly leaves sides alone, so a press often looks like nothing happened.

## Where it lives (checked by grep 2026-12-22)

- The rule and its words: `crates/lumap-session/src/scan/surface/snapping.rs` ("what one press of Snap to edges does to a surface", and what to say about each side).
- Where it is pressed: the canvas's right-click menu `crates/lumap-app/src/editor/canvas_menu.rs` (about line 323), and the inspector's *Fit to scan* menu in `crates/lumap-app/src/editor/panels/steps/surface_shape.rs`.
- Tests: `ui_tests/context_menu_tests.rs`, `surface_inspector_tests.rs`, `room_edges_tests.rs`.

## UI/UX

- Before: hovering or focusing *Snap to edges* (in either menu) draws, on the canvas only, the sides that would move as a dashed line at their new place, and marks the sides that would stay with a small "stays" label. With the keyboard the same shows when the item has the focus. Not on the projector unless the person is already working on the wall with handles shown; never during a live show.
- If nothing would move, the item says so before the press: "Snap to edges (nothing nearby to snap to)" and is disabled with the reason as hover: "No edge within 20 px of any side, or two edges are too close to choose between."
- After: one line where the person is looking (the status line, and the single-surface card): "Moved the left and top sides. Right and bottom stayed: two edges were too close to choose." The words come from `snapping.rs`, one place.
- One undo step. A side moved too far is the likely mistake: Undo is named in the line ("Undo puts them back").
- An expert sees the distance each side moved in px in the hover.
- Accessible names: the menu item's name carries the result ("Snap to edges: 2 sides will move").
- Guide: `docs/rig/scan.md`, where Snap to edges is explained. CHANGELOG under Added.

## Done looks like

- A UI test opens the menu on a surface next to a fake scan's edge, reads the item's name with the count, presses it, reads the result line and the moved corners, and undoes it; a second with no edge nearby finds the item disabled with its reason; a third on the single-surface card reads the result there.
- "A real room must show whether the rule is too careful" is a try-out card in `tryout/` (how many sides moved, how many should have), not something to claim from tests. If the room says it is too careful, that is a new task with the numbers.

## Docs & ADRs to update

- docs/rig/scan.md where Snap to edges is explained.

Note (2026-12-22, crew4-snap): Written 2026-12-22, not built or run: see docs/plans/untested/snap-to-edges-shows-what-it-will-do.md
