---
id: the-camera-is-set-for-the-scan
title: lumap sets the camera's focus, exposure and white balance for a scan and gives them back
status: open
priority: 2
area: scan
files: [crates/lumap-sources/src/live_input/camera/mod.rs,crates/lumap-session/src/scan/session_tick.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. Nothing sets a webcam's or phone's focus, exposure, gain or white balance, and every commercial scanner asks for them to be manual. First try on the real webcam whether another program may set them while ffmpeg streams (Windows 11 build 26100 shared mode); it decides the design. Then: settle on half-lit stripes, focus by their contrast, lock, read back, compare the first and last photo, put the owner's values back also after a crash. A second set of values for live tracking (short shutter). Where a camera refuses, say so once and mend with the projector's light.

## Docs & ADRs to update
docs/rig/scan.md, docs/platforms.json
