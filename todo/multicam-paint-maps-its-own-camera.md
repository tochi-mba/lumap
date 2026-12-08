---
id: multicam-paint-maps-its-own-camera
title: Hand paint from the desk webcam is not mapped through the wall camera's scan
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/room.rs, crates/lumap-core/src/project/camera.rs]
depends: []
added: 2026-12-08
---
room.rs (to_source, pen_position) and hand_cursor map the vision worker's pixels through the wall camera's scan.corr even when the hands come from draw_device. When the drawing camera is not the scanned one, map through the drawing camera's own zones or map, never another camera's scan. Done: a test with draw_device set maps hands through the drawing camera. See docs/plans/multi-camera.md.
