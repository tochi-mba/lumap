---
id: camera-off-clears-the-companions-view
title: Turning the camera off clears the companion's camera view too
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/steps/companion_vision.rs, crates/lumap-app/src/editor/panels/camera_pill.rs]
depends: []
added: 2026-12-21
---
Left from camera-off-wins-over-an-open-under-way (2026-12-21). When cameras are turned off, forget_pictures clears every live camera picture the app holds except the companion's camera view preview (companion_vision.rs about 240 and 314), which keeps its last rendered texture in egui's memory. Clear it with the rest, and add a UI test that turning cameras off leaves no camera picture on any panel (the on-screen clearing has no test today). netcam_probe.rs is at 977 lines.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): the companion's camera preview is `vision_preview` in
`crates/lumap-app/src/editor/panels/steps/companion_vision.rs` (328 lines);
`forget_pictures` exists in `crates/lumap-sources/src/source_set_late.rs` and in
`panels/steps/camera_wifi.rs`; the switch is *Turn the camera off* / *Turn the camera on
again* in `panels/camera_pill.rs`. `netcam_probe.rs` is at 982 lines of the 1000 allowed:
do not add to it.

Done looks like:
- A UI test in `ui_tests/camera_use_tests.rs` shows a fake camera's picture on every panel
  that can show one (the camera card, the companion's view, the scan sheet, Borrow a
  Colour), presses *Turn the camera off*, and finds no camera picture on any of them in the
  next frame: each shows its "camera is off" state instead.
- The same test turns the camera on again and sees fresh pictures, not the old one.
- The list of panels in that test is taken from one place in the code, so a new panel with
  a camera picture fails the test until it is added.

UI/UX:
- What the person relies on: after *Turn the camera off*, no picture from the camera is on
  the screen anywhere, at once. The companion's view then says "The camera is off" with
  *Turn the camera on again*, not a frozen last frame and not an empty grey box.
- The same holds for what leaves the app: the companion's published view
  (`/api/companion/view.png`) must not serve the old picture either; add that to the test
  if it is not covered.
- Nothing on the wall changes. Works the same in a show.
- Docs: `docs/rig/camera.md`, "When the camera is on"; CHANGELOG under Fixed.

Size: one small change. Privacy: a reviewer reads it.

## Docs & ADRs to update

docs/rig/camera.md, When the camera is on.
