---
id: overhaul-p4-wire-stereo-touch-beam
title: Wire stereo 3D room depth (VirtualLight/WaterLevel), two-view 3D Touch, and BeamMask dimming
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth.rs, crates/lumap-vision/src/touch.rs, crates/lumap-vision/src/shadow.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-render/src/shaders/post.wgsl, crates/lumap-render/src/gpu.rs]
depends: [overhaul-p4-actioncam-multicam-sync]
added: 2026-12-12
---
Connect Batch 16 multi-camera vision modules (3D stereo depth, 3D touch vs hover, and eye-safe beam dimming) end-to-end.

What & Why:
- `depth::triangulate_two_camera_room`, `virtual_light_shade`, `water_level_mask`, `touch::classify_two_view_hand_touch` / `TouchCueTrigger`, and `shadow::side_camera_beam_mask` / `apply_beam_dimming` currently have 0 production callers outside `lumap-vision`.

Changes:
1. Estimate calibrated `CameraPose` pairs from shared projector correspondences (`corr_a`, `corr_b`) + wall plane scale; build and cache `StereoRoomCloud` in `ScanData` when >= 2 views exist (replacing synthetic sine depth in Walkaround 3D preview!).
2. Expose `VirtualLight` (movable 3D room light shading real depth contours) and `WaterLevel` (flooding below configurable 3D height) as runnable Room Effects in `editor/room.rs` / `lumap-render`.
3. When dual views track hands (`Main` + `SecondView`/`Drawing`), pipe fingertip rays into `classify_two_view_hand_touch` + `TouchCueTrigger` in `live_camera.rs` so touching a 3D box triggers cues while hovering does not.
4. Add an `"Eye-safe beam dimming"` toggle for `SecondView` cameras: compute `side_camera_beam_mask` in the Vision worker and upload an `R8Unorm` feathered mask texture sampled directly inside `lumap-render/src/shaders/post.wgsl`.

Done looks like:
- End-to-end tests calibrating two synthetic views into `StereoRoomCloud`, rendering `VirtualLight`/`WaterLevel`, firing `TouchCueTrigger` on touch but not 15cm hover, and verifying `post.wgsl` zeroes RGB pixels masked by `BeamMask`.
