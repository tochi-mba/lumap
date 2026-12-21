---
id: slow-work-still-on-the-frame
title: The camera list, the camera stop and a stuck input helper have limits; say is capped
status: open
priority: 2
area: sources
files: [crates/lumap-sources/src/live_input/camera/ffmpeg.rs]
depends: []
added: 2026-12-21
---
Left from off-the-frame-leftovers (2026-12-21). The camera list has no timeout (camera/ffmpeg.rs run_list uses .output(): use run_limited with video::PROBE_TIMEOUT). Stopping a camera kills ffmpeg and waits under the child lock (FfmpegStream::end, called from the camera hub's stop on the frame thread): wait aside or with a limit. A PowerShell input helper stuck on one line is reported (live_input/input_helper.rs silent()) but never ended and restarted. POST /api/companion/say (lumap-control web/companion.rs about 216) has no length cap while /tell takes 2000 characters: cap it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
