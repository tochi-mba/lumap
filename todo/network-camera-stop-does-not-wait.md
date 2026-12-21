---
id: network-camera-stop-does-not-wait
title: Stopping a network or action camera never waits on the frame
status: open
priority: 3
area: camera
files: [crates/lumap-sources/src/live_input/camera/reap.rs]
depends: []
added: 2026-12-21
---
USB cameras now hand their ffmpeg to a reaper on stop (camera/reap.rs). netcam_ffmpeg.rs and the action camera streams were not checked for the same kill-and-wait on the frame thread. Check and, if so, use the reaper. Never stop an action camera stream that was not already being stopped.

## Docs & ADRs to update
None unless a sentence changes.
