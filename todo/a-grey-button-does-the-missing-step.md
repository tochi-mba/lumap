---
id: a-grey-button-does-the-missing-step
title: A greyed button offers the missing step instead of only naming it
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/canvas_menu.rs]
depends: []
added: 2026-12-21
---
The app has 238 places that explain a greyed control only when the mouse rests on it, and 38 lines that say to scan first, most with no button. Examples: canvas_menu.rs (Look closer, Check on the wall: 'Scan this projector in Rig first'), content.rs ('Add a projector in Rig first', whose button only goes to Rig), companion_ui.rs ('Turn on Speak aloud (TTS) first'), companion_studio.rs ('Tick Listen through microphone first'). Go through them all. Where one step is missing the control stays alive and offers it: 'This needs a scan. Scan now?', then carries on with what was asked. A switch that needs another turns both on and says so. Turning on a microphone, camera or anything that leaves the computer still asks. Where nothing can be done, the reason stands beside the control, not in a hover. Refused in a show as now. Split by panel.

## Docs & ADRs to update

The pages of the panels changed.
