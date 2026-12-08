---
id: multicam-moved-uses-main
title: The camera-moved check compares the main camera, never the desk webcam
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/moved.rs, crates/lumap-app/src/editor/camera.rs]
depends: []
added: 2026-12-08
---
moved.rs takes CameraHub::current(), the first open stream, which is the desk webcam when hand paint has it open, and compares it with the wall camera's scans. Use the show's camera by name and skip the check when ScanInfo.camera names another camera. Done: a test with two cameras open where only the desk one changes says nothing moved. See docs/plans/multi-camera.md.
