---
id: fingertip-touch-from-two-cameras
title: Touching a surface with a finger starts a cue, seen by two cameras
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/touch.rs, crates/lumap-session/src/scan/room3d.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: []
added: 2026-12-15
---
Split from stereo-camera-poses-from-scan. The poses exist (ScanData::room3d()) and stereo_pose_tests.rs shows a finger on a box firing TouchCueTrigger and one 15 cm in front not. Left: hand tracking on the second camera's frames (on its own thread, the hub's stream, never a second open), the two pictures matched in time by each camera's measured lag, a field for the distance between the cameras measured by hand (StereoRoom::in_metres; a scan cannot measure it and lumap must not guess), the surface's plane from the room's points, and a cue to pick per surface. Guess: a phone's lag of half a second makes a tap feel late, so say the delay. Done: an app test with two fake cameras where a touch fires the cue once and a hover does not.
