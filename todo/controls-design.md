---
id: controls-design
title: Design: one name for delete, bend and fit, and nothing that only a right-click can do
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/steps/map_views.rs, crates/lumap-app/src/editor/panels/steps/map_actions.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/steps/surface_shape.rs, crates/lumap-app/src/editor/panels/steps/surface_precise.rs, crates/lumap-app/src/editor/panels/steps/outliner.rs, crates/lumap-app/src/editor/canvas_menu.rs, crates/lumap-app/src/editor/wall.rs, crates/lumap-app/src/editor/frame.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
| Where | Now | Should be |
| --- | --- | --- |
| map_actions.rs:411, map_inspector.rs:107, map_actions.rs:179 | "Delete", "Delete surface", "Delete this surface": one action, two of them on screen together | "Delete", spoken "Delete door". Only in the inspector, set apart at the end, and in the right-click menu. Not on the canvas bar |
| map_actions.rs:382, surface_shape.rs:152,249, canvas_menu.rs:259 | "Curve" / "Corners" and "Make it curved" / "Back to four corners" | "Bend it" / "Back to four corners", in the inspector; hover shows the net of points over the surface |
| map_actions.rs:174, surface_shape.rs:65 | "Reset warp to full frame" and "Reset shape": the same call (`set_warp` with the default) | "Fill the whole picture" in both, with the preview outline: it is not a small reset |
| map.rs:100, canvas_menu.rs:87; map_actions.rs:345, map_inspector.rs:219 | "Fit view" / "Fit the view" move your eye; "Fit" / "Fit the projector" change the surface | "Show all of it" for the eye; "Fill the whole picture" for the surface, if it is the same thing, else say what it keeps |
| map.rs:143 and map_views.rs:332 | A toggle "Stage view" beside a list that can also say "Stage view" | One control: the list, with the Stage as its last choice; T still works |
| map.rs:96,126,267,272,285,320,325; frame.rs:446,450; map_inspector.rs:74 | Frameless: Snap, projector tabs, Find surfaces, Pick Surface, Pin a point, Edit on the wall, Hands; Surfaces / Library | `toggle` and `choice` |
| map.rs:272, canvas_menu.rs:82 | "Pick Surface", "Magic Wand", "wand" | "Pick a thing in the photo"; hover outlines what a click would take, if the wand is fast enough |
| map.rs:298 | "Balance levels" lowers several surfaces, unnamed | "Even out bright and pale", and after it "Lowered door and shelf. Undo brings them back" |
| outliner.rs:316,338,570,592 | Eye and lock: "Show or hide X", "Lock or unlock X", no state | A toggle to a screen reader: "X shown", "X locked", pressed or not |
| outliner.rs:375 | Rename a group only by right-click | A "..." button on the row, for all of the row menu, reachable by Tab |
| outliner.rs:148 | Dots by colour alone | A word on hover and focus, and a different shape |
| surface_precise.rs:88 | Learning a fader for opacity: no way out beside it | The same button reads "Stop waiting" while it waits |
| map_actions.rs:49,92,104,146; map.rs:209,307; canvas_menu.rs:600,616; wall.rs:132,158 | Refusals in the 4-second line | `Editor::problem`, with what to do |

The canvas bar then holds what is used every minute: pick, snap, edit on the wall. The rest is in the
inspector of the thing it changes.

Done when: a test finds no two controls of one name with a surface selected at 1400x900, 1024x680 and
800x500; every row action is done with the keyboard alone; and the same press, from the bar, the inspector
and the menu, has the same words.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
