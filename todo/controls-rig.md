---
id: controls-rig
title: Rig: test pictures switch off where they switch on, and deleting a projector says what goes with it
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/panels/steps/setup_checks.rs, crates/lumap-app/src/editor/panels/steps/rig_menus.rs, crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-session/src/state/objects.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
The camera card (camera.rs, camera_slots.rs, camera_wifi.rs) belongs to the camera branch.

| Where | Now | Should be |
| --- | --- | --- |
| setup.rs:321 | "Gamma match" puts grey steps on the wall; pressing again does nothing; Off is in the list of patterns | `toggle` "Match the greys": pressed again it takes them away. A line at the top of the card says "A test picture is on the wall" with "Take it away" |
| setup.rs:245, rig_menus.rs:385 | "Delete projector"; its surfaces go too (state/objects.rs:423), unsaid | "Delete left and its 4 surfaces"; then in the status line "Deleted left and 4 surfaces. Undo brings them back". In the name menu, set apart, not in the column |
| setup.rs:211 | "Identify on the projector" flashes every projector | "Flash the names" |
| setup.rs:351 | "Show it on the wall", the same as "Open window" above it | One button, the words of `controls-top-bar` |
| setup.rs:93, inspectors.rs:153 | "One projector per display", "Add projector", "+ projector", "Create 1 projector" | "Use every display" and "Add a projector"; the welcome page the same |
| setup.rs:397 | "Rescan" | "Look for displays again" |
| setup_checks.rs:64, rig_menus.rs:20 | "Check its position" / "Check where it lands" | "Did it move?" |
| rig_menus.rs:177 | A typed space becomes "-" without a word | Keep the space as a name (`names-a-person-would-use`); until then show the result under the box while typing |
| setup.rs:669 | "Blend gamma: 2.20" | A slider "Seam: darker ... brighter" in place, the number in Precise |

**A card of seven equal rows** (rename, remove, rotate, mirror and a choice, on projector and camera cards).
Daily: on or off, the test picture, "Did it move?". Once, at setting up: which display, the name, turned or
mirrored, colour. Hardly ever: delete, numbers. So: the name is the title, with a "..." menu (Rename,
Turn the picture, Mirror, and Delete last, set apart); under it one line of what it is doing now; then the
daily controls; then one fold, "Set up once". Write it as one helper here, for the other cards to use.

Done when: no test picture is left on a wall by a press that has no off beside it; a test deletes a projector
with surfaces and reads their number before and after.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
