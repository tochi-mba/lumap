---
id: camera-reopen-backs-off
title: A camera that opens then drops is not reopened twenty times a second
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/live_input/camera/reopen.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. On success wait is set to zero (reopen.rs 98-106), so a camera that opens then drops is reopened at once for ever: set FIRST_RETRY. A content camera is never restarted when it freezes (camera/source.rs 36-42); a failed screen capture is reopened every frame (live_input/screens/mod.rs 534-553). Plausible: the camera probe can spend the action camera's one stream (netcam_probe.rs 393-399): never run the ffmpeg preview once the control port answered.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
