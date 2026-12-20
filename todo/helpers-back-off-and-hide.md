---
id: helpers-back-off-and-hide
title: Helper programs back off, stay hidden and keep passwords out of sight
status: open
priority: 3
area: sources
files: [crates/lumap-sources/src/live_input/system_sound.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (updater, installer, subprocesses). Screen lister and system-sound helper respawn for ever with no backoff or log (screens/win.rs 313-328, system_sound.rs 672-730). The weather curl lacks the no-window flag (widget/weather.rs 39). A Wi-Fi password stays in a temp file for the whole join (actioncam_wifi.rs 836-863) and a network camera's password is in ffmpeg's argv (netcam_ffmpeg.rs 54). Orphans after an abort: ffplay without -autoexit, helpers that track the parent by id.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
