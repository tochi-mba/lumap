---
id: mixer-keeps-song-endings
title: The mixer does not cut song endings, and a soundboard loop ends with its show
status: open
priority: 2
area: music
files: [crates/lumap-session/src/state/av_sync.rs]
depends: []
added: 2026-12-21
---
Left from song-hold-has-a-limit (2026-12-21, which capped the wait for late sound at 8 s). The mixer kills ffplay and cuts song endings (audio/sink.rs); a soundboard loop outlives its show (room_audio.rs).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
