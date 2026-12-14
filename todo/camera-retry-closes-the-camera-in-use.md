---
id: camera-retry-closes-the-camera-in-use
title: Retry camera reopens the camera actually in use, even when none was picked
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/panels/scan/preflight.rs]
depends: []
added: 2026-12-14
---
In the Calibration Studio's Pre-Flight, the camera recovery row's 'Retry camera' only closes project.camera.device. When no camera was picked (device empty: lumap uses the first listed camera, which is the usual case for a phone webcam), it closes nothing and only refreshes the list, so a frozen phone webcam stays frozen and the user has to unplug or restart lumap. On the one-phone-webcam rig this is the button you press when the phone freezes. Done: Retry camera closes the camera the preflight panel actually resolved and is looking at (the 'selected' device it passes to turn::row), so the hub reopens it on its next ensure; a ui_tests case with a FakeRig whose first camera freezes, device left empty, clicks Retry camera and sees the stream reopened (a new stream Arc, status Starting then On).
