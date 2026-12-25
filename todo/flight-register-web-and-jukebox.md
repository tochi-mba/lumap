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

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): threads register with `lumap_core::flight::thread(name,
doing)`; today the camera reader (`crates/lumap-sources/src/live_input/camera/ffmpeg.rs`),
the content thread (`content_thread.rs`), the recorder (`recorder/writer.rs`), the heartbeat
(`crates/lumap-app/src/editor/flight.rs`) and the log writer do. `crates/lumap-control/src/web/mod.rs`
is at 999 of 1000 lines. The mixer is under `crates/lumap-sources/src/audio/` (`mixer.rs`)
and the jukebox in `crates/lumap-sources/src/jukebox/`.

No UI: nothing a person sees changes. The hang line in the log and the flight recorder's
report gain two names, which is what whoever reads a freeze report needs
(`docs/developers/logs.md` lists the names: add "web server" and "music").

Done looks like: `web/mod.rs` is split by concern and under the limit (`cargo xtask
file-lengths`); a test makes a hang event with the web server and the mixer running and
finds both in `threads_line`; what each "was doing" is a plain phrase ("answering a phone",
"mixing a song").

Size: one change (the split and the two registrations).

## Docs & ADRs to update

- docs/developers/logs.md and docs/adr/0014-flight-recorder.md; CHANGELOG.md if a person would notice.
