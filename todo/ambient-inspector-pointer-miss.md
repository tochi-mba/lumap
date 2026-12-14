---
id: ambient-inspector-pointer-miss
title: Find why pointer clicks miss the Ambient piece inspector's layer and piece buttons
status: open
priority: 3
area: tests
files: [crates/lumap-app/src/editor/ui_tests/ambient_tests.rs, crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs]
depends: []
added: 2026-12-14
---
In ambient_tests::the_room_canvas_picks_a_piece_not_the_surface_and_its_inspector_edits_it, a kittest pointer click on 'Remove layer layer-1' (after scroll_to_me and 20 frames) did nothing on CI (Linux and macOS); the test presses it, 'Send piece back' and 'Close piece inspector' by click_accesskit through its press closure. Found and fixed in the same hunt: the room canvas chips (dnd_drag_source laid a drag-only area over each button, so egui gave every press to the drag; now one click_and_drag button) and the piece cards' name (a long name ran under the brightness slider laid out after it). Ruled out for Remove by reading egui 0.37: tooltips (not interactable without interactive contents); a rect moving between frames (egui hit-tests the previous pass's rects, the same frame kittest reads the node rect from); the Add layer combo's popup (CloseOnClick closes it on the Starfield click); widgets overlapping it in layer_row (a horizontal_wrapped row, nothing laid over it). Left to check: whether Remove's centre falls in the left panel's floating scroll bar's 10 px sense rect (the Atmospheres grid is about 4 px wider than the panel, which may widen the content under the bar), by printing the node rect and the panel rect on CI. Done: the press closure is gone and the test clicks with the pointer, with the cause fixed if a person's click would miss too.
