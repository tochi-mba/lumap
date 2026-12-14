---
id: stereo-camera-poses-from-scan
title: Pose two scanning cameras from their shared projector correspondences, so stereo depth, VirtualLight/WaterLevel and 3D touch can run
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-14
---
lumap-vision has triangulate_two_camera_room, virtual_light_shade, water_level_mask and classify_two_view_hand_touch, but all of them take calibrated CameraPose values and nothing in lumap makes one: a scan with a SecondView (scan.views) has two Correspondence maps of the same projector and no poses. Wanted: estimate both cameras' poses (intrinsics from the image size and a fitted focal length, extrinsics from the shared projector pixels; metric scale from the wall plane or a known projector throw) in lumap-vision, cache a StereoRoomCloud in ScanData beside merged(), and use it for the Walkaround 3D preview instead of the synthetic depth. Then: VirtualLight and WaterLevel as Room effects (RoomEffect variants, room/light_fx.rs), and live_camera.rs piping Main and SecondView fingertips through classify_two_view_hand_touch into TouchCueTrigger. Done: a test that recovers two synthetic poses from two rendered correspondences within a few mm, and one that fires a TouchCueTrigger on touch and not on a 15 cm hover.
