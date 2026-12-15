---
id: controls-ambient
title: Ambient: a preview ends by itself, replacing a scene says so, and text shows its better place before it moves
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/panels/steps/now_playing.rs, crates/lumap-app/src/editor/panels/steps/ambient/studio.rs, crates/lumap-app/src/editor/panels/steps/ambient/pieces.rs, crates/lumap-app/src/editor/panels/steps/ambient/piece_menu.rs, crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs, crates/lumap-app/src/editor/panels/steps/ambient/room_canvas.rs, crates/lumap-session/src/state/ambient.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
| Where | Now | Should be |
| --- | --- | --- |
| ambient_inspectors.rs:455-493 | "Flat sharp bands for text" and buttons "Use left - scanned - 120 lift (67%)", sometimes two alike. A press moves the surface to other corners and even another projector | Title "Sharper places for this text". Buttons "Right of the door, very sharp"; two alike get "upper" and "lower". Hover or focus outlines the place; the one in use is marked; a press on it, or "Back to where it was", returns |
| ambient/piece_menu.rs:99 | "Preview piece now" turns the whole scene on and leaves it | Shows this piece for 10 seconds; the item reads "Stop the preview" meanwhile. Also a button on the row, not only right-click |
| ambient_sections.rs:207 | Sound "Preview": plays it once, no stop | "Listen", then "Stop" |
| ambient.rs:189 | "Use what is on the wall" replaces every piece (state/ambient.rs:660) | "Make the scene from what is on now"; with pieces there, the hover says "Replaces your 5 pieces. Undo brings them back" and so does the status line after |
| ambient.rs:199 | "Clear ambient" | "Empty the scene (5 pieces)", with the same line after |
| ambient/studio.rs:49, ambient.rs:217 | "Atmospheres"; the hint says "Pick a preset above" | "Atmosphere" everywhere, also in the palette |
| ambient/studio.rs:95, ambient_sections.rs:76 | "Ambient theme" and "Style pack" | "Style" |
| ambient_sections.rs:52, show_mode.rs:198 | "Ambient brightness" and "Ambient level", one value | "Scene brightness", in per cent (show_mode.rs is in `controls-perform`) |
| ambient_sections.rs:135 | Frameless "Hold it off" | `toggle` "Keep the scene off". The phone says the same (`controls-phone`) |
| ambient_sections.rs:322 | "Lat", "Lon" | "Sunrise and sunset for" a city from a list; the numbers under it |
| ambient/pieces.rs:199,258 | Frameless "Customize", "Backdrop"; also "Settings" and "Edit piece..." | One way in, "Change..."; "Behind the others" as `toggle` |
| ambient/inspector.rs:74-200, now_playing.rs:17, ambient_inspectors.rs:126, ambient_widget_inspector.rs:37-301 | "Piece visible", "Piece sound", "Now playing style", "Glow brightness", "Widget kind", "Widget brightness cap" (cut off at 1400 points in a picture) | Seen: "On", "Sound", "Style", "Brightness", "Kind", "Not brighter than"; spoken: in full, with `named` |
| ambient_widgets.rs:253 | Gallery "Add Clock": nothing shows there is one already | After a press the row reads "On door" with "Take off" beside "Add another" |
| ambient_sections.rs:55,65; ambient_inspectors.rs:73 | Sliders without their number | Per cent shown |

Also one line at the top that answers the question at bedtime: "On until 07:00" or "On until you turn it
off" (from the pieces' hours and the day's schedule).

Done when: tests preview a piece and find the scene as before 10 seconds later; move a text to a band and
back; and the line at the top follows a change made by OSC.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
