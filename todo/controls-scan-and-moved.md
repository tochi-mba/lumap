---
id: controls-scan-and-moved
title: Scanning: what a check costs is said before it starts, and a bumped projector has one clear button
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs, crates/lumap-app/src/editor/panels/scan/stage.rs, crates/lumap-app/src/editor/panels/scan/mod.rs, crates/lumap-app/src/editor/panels/scan/spots.rs, crates/lumap-app/src/editor/scan/align/sheet.rs, crates/lumap-app/src/editor/panels/follow_wizard.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
The camera branch rewrites scan/preflight.rs and part of scan/mod.rs: start from it.

| Where | Now | Should be |
| --- | --- | --- |
| studio.rs:198 | "Each one takes seconds and changes nothing until you say so." above five checks; "Sharpen unsure spots" starts a run of close-ups that join the scan (`sharpen_unsure_spots`) | The sentence goes; each row says its own: "2 seconds, changes nothing", "some minutes, makes the scan finer. You can stop it" |
| studio.rs:306-312 | "Dim" and "Mask" on a glare spot: one press, no words on how much | "Dim door a little" and "Cut this spot out of door"; hover shows the spot on the canvas; afterwards the same button undoes it |
| studio.rs:40,153; spots.rs:185,259,278; align/sheet.rs:221 | Frameless choices; projector ids | `choice` |
| studio.rs:13,231 | "Check & fine-tune" / "Check position"; elsewhere the same window is "Room Calibration Studio" (command_palette.rs:355) and the same check is "Check its position" and "Check where it lands" | "Check the picture" for the window (one-word-for-one-thing), "Did it move?" for the check, everywhere; `controls-rig` uses the same words |
| stage.rs:79, scan/mod.rs:344 | "What the camera sees" keeps the last picture when the camera has stopped | Dim it, with "The camera stopped 5 s ago" across it |
| walkaround_ui.rs:297 | "Good spot - take the photo" in red | The signal colour; red is for danger. Not only colour: a tick |
| walkaround_ui.rs:324 | Text says "press Take photo"; the button is "Take photo from here" | Build the text from the button's constant |
| follow_wizard.rs:95-135 | "The projector moved", "left shifted 14 px", buttons "Re-fit" (small), "Redesign" (bright), "Ignore" | "The projector was bumped. Put the picture back?" Bright: "Put it back"; small: "Choose new places...", "Leave it". Hover outlines where each surface would go. The same words as `bumped-put-it-back` |

Done when: a test reads the cost beside every check, stops the long one half way and finds the old scan
whole; and a picture of a camera that died is never shown without its age.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
