---
id: camera-off-clears-the-companions-view
title: Turning the camera off clears the companion's camera view too
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/live.rs]
depends: []
added: 2026-12-21
---
Left from camera-off-wins-over-an-open-under-way (2026-12-21). When cameras are turned off, forget_pictures clears every live camera picture the app holds except the companion's camera view preview (companion_vision.rs about 240 and 314), which keeps its last rendered texture in egui's memory. Clear it with the rest, and add a UI test that turning cameras off leaves no camera picture on any panel (the on-screen clearing has no test today). netcam_probe.rs is at 977 lines.

## Docs & ADRs to update

docs/rig/camera.md, When the camera is on.
