---
id: multicam-model
title: Cameras have roles: main, second view, audience view, drawing, film only
status: open
priority: 1
area: camera
files: [crates/lumap-core/src/project/camera.rs, crates/lumap-app/src/editor/camera.rs, crates/lumap-app/src/editor/live.rs]
depends: []
added: 2026-12-08
---
CameraSetup gains views: Vec<CameraView { id, name, kind: Device|ActionCam, role }> (serde default, no schema bump); device stays Main, draw_device stays Drawing. The hub reports status per camera; current() goes; camera_device() becomes camera(role); camera_busy is per camera. Lab: GET /lab/cameras.json, ?camera=<id> on /lab/camera.png, {do:camera, camera:<id>}. Done: old shows load unchanged, tests for roles and per-camera busy. See docs/plans/multi-camera.md.
