---
id: camera-password-off-the-command-line
title: A camera's password is not on ffmpeg's command line
status: open
priority: 2
area: security
files: [crates/lumap-sources/src/live_input/camera/remembered.rs]
depends: []
added: 2026-12-22
---
From the review of 2026-12-22. Other programs of the same user can read ffmpeg's command line, and with it a network camera's password. RTSP has no header option. Try a list on stdin or a small local proxy for HTTP cameras; both need a real camera. Also: ffmpeg does not check https certificates by default, an rtsps redirect or one after login is still followed, and calls to the password store have no time limit.

## Docs & ADRs to update

- docs/rig/action-camera.md, where the password is explained.
