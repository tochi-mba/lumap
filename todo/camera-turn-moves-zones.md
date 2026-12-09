---
id: camera-turn-moves-zones
title: Turning the camera turns its zones and keeps its scans
status: open
priority: 3
area: camera
files: [crates/lumap-app/src/editor/camera/upright.rs, crates/lumap-app/src/editor/scan/data.rs, crates/lumap-core/src/project/camera.rs]
depends: []
added: 2026-12-09
---
Camera rotation (project.camera.view) sets the picture upright where frames enter lumap, and a scan taken with another view is put out of use until the projector is scanned again. Two things are left: (1) camera zones are kept in normalised camera coordinates, so turning the camera leaves them where they were in the picture, now on a different part of the room: move them through CameraView::to_raw/from_raw in the same edit. (2) Instead of asking for a new scan, a quarter turn or flip with the same crop is an exact pixel permutation of cam2proj.png, camera.png, white.png, black.png and sharp.png (and the troubles' areas), like ScanStore::shift_all does for a camera move: rewrite the scans in the new view. Done: turning the camera keeps zones on the same part of the room, and keeps scans in use, with tests on a synthetic scan.
