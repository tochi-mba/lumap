---
id: flight-register-web-and-jukebox
title: A hang also says what the web server and the music were doing
status: open
priority: 3
area: perf
files: [crates/lumap-control/src/web/mod.rs]
depends: []
added: 2026-12-20
---
run.hang lists what the content thread, the camera reader, the recorder and the heartbeat last said. The web server (lumap-control web/mod.rs, at 1000 lines) and the jukebox's mixer are not registered with lumap_core::flight::thread because their files are at the length limit. Split the files, then register both. Done when a hang event in a test lists them.

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
