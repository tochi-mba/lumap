---
id: rig-camera-row-wraps-a-letter-a-line
title: The Rig panel's Camera row does not wrap its label one letter a line
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/steps/turn.rs]
depends: []
added: 2026-12-15
---
Seen on the rig at 125% with the editor maximised on a 1920x1080 laptop: the 'Camera' label beside the camera's combo box is drawn one letter under another, and 'as the camera sends it' breaks in the middle. The row gives the label whatever width the combo leaves. Done: the label keeps its width and the combo shrinks or moves to the next line; a screenshot test at 1536x864 points (1920x1080 at 125%) shows the row.
