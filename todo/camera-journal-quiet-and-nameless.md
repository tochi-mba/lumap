---
id: camera-journal-quiet-and-nameless
title: The log does not repeat a frozen camera every frame, name the device, or call a phone's start-up an error
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/journal.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: the app log grew to 850 lines in minutes from 'camera: Frozen { name: ..., same_frames: N }' written every frame with a growing count, and it wrote 'camera failed: the camera is sending no picture...' at ERROR while a phone webcam was simply starting. The Frozen and On lines print the device name, which on a phone camera holds a person's name. Done: a status is logged when its kind changes, not when its counter does; the name is left out (say which slot instead); black or a spinner within the first seconds after opening is INFO; a test of the journal with a frozen camera counts its lines.
