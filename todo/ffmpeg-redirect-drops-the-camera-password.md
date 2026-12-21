---
id: ffmpeg-redirect-drops-the-camera-password
title: Check on a real ffmpeg that a camera redirect to another host carries no password
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/netcam.rs]
depends: []
added: 2026-12-21
---
Left from camera-password-only-to-its-camera (2026-12-21). On the ffmpeg path (RTSP, HTTPS) the password rides in the URL's userinfo; the code relies on ffmpeg dropping it when the camera answers with an absolute Location on another host. Needs a run against the bundled ffmpeg with two loopback listeners. Find cameras accepts private address ranges rather than this computer's actual networks, because lumap-sources cannot see lumap-control's interface list.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
