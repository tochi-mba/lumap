---
id: frozen-camera-and-screen-capture-restart
title: A frozen camera is restarted, a failed screen capture backs off, and the probe never spends the action camera's one stream
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/live_input/camera/source.rs]
depends: []
added: 2026-12-21
---
Left from camera-reopen-backs-off (2026-12-21, which fixed the reopen pauses). Camera content that freezes is never restarted (camera/source.rs); a failed screen capture is reopened every frame (screens/mod.rs); the probe can spend the action camera's one stream per power-on (netcam_probe.rs).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
