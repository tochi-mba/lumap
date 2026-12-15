---
id: rig-look-through-shows-the-picture
title: Look through it shows the camera's picture in the Rig panel
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: with the phone camera on (1280x720, the state said on) and 'Look through it' pressed in the Rig panel, no picture was visible anywhere in the panel. Not checked whether it was drawn below the fold or not drawn at all. Done: pressing it shows the picture right under the button (scrolled into view if need be), and a UI test with a fake camera finds the picture's image widget.
