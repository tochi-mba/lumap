---
id: zones-keep-a-mask
title: Zones are measured on a small picture with a mask kept for each
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/motion.rs, crates/lumap-session/src/vision.rs]
depends: []
added: 2026-12-15
---
MotionDetector::zone tests every pixel of the camera's picture against the zone's outline for every picture. Left over from one-camera-desk: keep a mask per zone until its outline or the picture's size changes, and look for motion on a picture 160 wide, at most 10 times a second. Presence alone is already read 5 times a second. Done when a test shows the same readings as before on both sizes and the worker publishes how long each job takes.
