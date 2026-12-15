---
id: controls-companion
title: Companion: one idea, "keep away from", shown on the canvas, with the same press to allow again
status: open
priority: 3
area: companion
files: [crates/lumap-app/src/editor/panels/steps/companion_ui.rs, crates/lumap-app/src/editor/panels/steps/companion_canvas.rs, crates/lumap-app/src/editor/panels/steps/companion_menu.rs, crates/lumap-app/src/editor/panels/steps/companion_vision.rs, crates/lumap-app/src/editor/panels/steps/companion_studio.rs, crates/lumap-app/src/editor/panels/steps/companion_thresholds.rs, crates/lumap-app/src/editor/panels/steps/companion_connect.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
`companion-one-box` settles talking to it, `companion-rights-and-undo-tonight` what it may change. This is
where it may go and how its card reads.

| Where | Now | Should be |
| --- | --- | --- |
| companion_ui.rs:468,529,543,573; companion_canvas.rs:91 | "dead zone", "Keep-out", "Block surface", on the canvas "AI zones" | "Keep away from": one list. Each surface and each drawn area is a row with one `toggle`; hover lights it on the canvas. Canvas tag: "Companion keeps away" |
| companion_ui.rs:529 | "Block surface" adds; taking it back is elsewhere | The `toggle` of that surface's row |
| companion_vision.rs:145,156 | "Allow door" and "Block door", two words without a frame for each surface: 12 surfaces, 24 equal buttons | "May look at": everything, or only these (a tick per surface) |
| companion_ui.rs:597-617 | X, Y, W, H as rows | Under Details; dragging on the canvas is the way |
| companion_ui.rs:53, companion_vision.rs:21 | "Enable AI Companion", "Enable AI vision feed" | "Companion on the wall", "Let it see the wall" |
| companion_studio.rs:164 | "Talk now": a toggle that reads as a caption while the microphone is off | `toggle` "Microphone", with "listening" beside it, as clear off as on |
| companion_studio.rs:53,98; companion_thresholds.rs:42,49; companion_connect.rs:138 | Frameless tabs and choices | `choice` |

Done when: a test adds and removes a keep-away for a surface with the same control, and the card has fewer
than 12 controls in sight with 12 surfaces mapped.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
