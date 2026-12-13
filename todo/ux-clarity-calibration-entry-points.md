---
id: ux-clarity-calibration-entry-points
title: Collapse the scattered calibration and controller-locate entry points into one clear hub
status: open
priority: 1
area: scan
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/scan/studio.rs, crates/lumap-app/src/editor/panels/scan/done.rs, crates/lumap-app/src/editor/panels/steps/gamepad_ui.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs]
depends: []
added: 2026-12-13
---
The camera card offers "Calibration Studio", "Check projector drift" and "Verify & Refine..." side by side (camera.rs:389-405), and studio.rs repeats "Check projector drift" / "Check position" / "Check glare". done.rs adds "Sharpen unsure spots", and the surface inspector adds "Look closer". Users cannot tell these apart. Give the camera card one "Scan room" primary plus one "Check & fine-tune..." entry that opens Calibration Studio on a clear checklist (Drift, Position, Glare, Close-ups), each with a one-line "use this when..." note. Controller location: there are five entry points (camera.rs:464 "Locate controller", done.rs:217 "Re-locate controller", gamepad_ui.rs:156/172 "Locate in room", lamp_ui.rs:219/231 "Locate for Light Bridge" twice). Build one shared locate widget showing status (located / not located / controller off) and use it everywhere.

Source: UI/UX clarity audit 2026-12-13 (scan/setup and show/live panels, user screenshots).
