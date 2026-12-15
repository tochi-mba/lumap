---
id: controls-library-and-effects
title: Try an effect on the wall and take it off again in the same place
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-app/src/editor/panels/steps/library_menu.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/roomview.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/scan/done_menu.rs, crates/lumap-session/src/room/whole.rs, crates/lumap-session/src/room_view.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
This is the owner's complaint about "Put light here", in the rest of the library. The worker on
`room-parts` has that one list; this is everything beside it. `who-sees-what` and
`quiet-screen-until-you-ask` also touch scan/done.rs: take after them.

| Where | Now | Should be |
| --- | --- | --- |
| scan/done.rs:109-130 | "Try on your wall now: Snow that settles / Trace the room / Bouncing light". The press adds a surface over the whole frame to the show (`whole::lay`), opens the window and leaves for Design. Nothing says so and nothing takes it off | Three `choice` tiles that stay on the scan result. The first press shows it on the wall, not in the show; pressing it again, another one, Esc or leaving takes it off. Then "Keep it in my show" is the one that adds. While live: greyed, "Stop the show first" |
| roomview.rs:93 | "Lay over the room": a surface on every scanned projector; a second press does nothing and says nothing | "Put it over the whole room", then "Take it off the room" in the same place |
| content.rs:420-434 | Nothing selected: one press puts the tile on every surface of the shown projector, or makes one. A small line says so | Keep the line. Hover or focus on a tile outlines, on the canvas, every surface it would go on, with "goes here"; with none, the words "makes a new surface over the whole picture" |
| content.rs, tiles | The tile that is on the selected surface is pressed like any other | Marked and spoken "on door now"; pressing it again takes it off (back to what was there), as the owner asked |
| library_menu.rs | Settings, favourite and remove only by right-click | The same menu from a "..." on the tile, shown on hover and focus |
| content_drop.rs:17-23; scan/done.rs:71,335-352 | Frameless filters and layers: Relief, Focus blur, Unreached shadows, Troubles, Room features | `toggle`: "How deep", "How sharp", "Where no light reaches", "What went wrong", "Edges and corners" |
| scan/done.rs:137, done_menu.rs:12 | "Show it on the wall" plays a film of the edges | "Play the room on the wall", then "Stop" while it plays |
| room.rs:525 (drawing webcam) | A frozen webcam keeps its last picture | Dim it and say "This picture is 12 s old" (the camera hub watches for frozen ones) |
| content.rs:787-813; content_drop.rs:309,314; content_features.rs:106; library_menu.rs:343,373; room.rs:219-222; roomview.rs:37,57 | "Add a projector in Rig first." for 4 seconds | `Editor::problem` with a button that goes there |

Done when: a test presses a try-out, finds the show unchanged (no undo step, not dirty), presses again and
finds the wall as before; does the same for a library tile on one door, on all surfaces and with the show
live; and undo after "Keep it in my show" is one step.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
