---
id: a-short-shutter-for-live-hands
title: The webcam uses a short shutter while hands are followed
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs,crates/lumap-session/src/camera.rs]
depends: []
added: 2026-12-22
---
A moving hand is a smear in a webcam's automatic exposure of 1/30 s, and is lost. After the-camera-is-set-for-the-scan: a second set of values while the vision worker watches (1/128 s or shorter, gain raised to match, focus held), in shows too, so with its own switch, a rule for when a scan takes over, and the same file that gives the camera's own settings back. Think through lamp flicker and the projector's banding at that speed, a dark room where it makes the picture too dark, and cameras that cannot be set.

## Docs & ADRs to update

docs/interactive/hands.md and docs/rig/camera.md.
