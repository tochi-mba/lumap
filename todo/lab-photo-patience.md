---
id: lab-photo-patience
title: Lab photos wait as long as the camera is known to lag
status: open
priority: 2
area: lab
files: [crates/lumap-app/src/editor/lab/photo.rs]
depends: []
added: 2026-12-08
---
A phone camera over Wi-Fi needs about 1.8 s to settle and a median of 5 to 7 frames, or a
photo shows the previous pattern. The scan already measures the camera's delay
(`live.camera_lag`). Use it for the defaults of `GET /lab/camera.png` and the lab's Taker.

Done: tests with a lagging fake camera, docs/lab.md.
