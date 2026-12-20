---
id: song-hold-has-a-limit
title: A song that stops arriving cannot hold the show for ever
status: open
priority: 1
area: audio
files: [crates/lumap-session/src/state/av_sync.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. The audio hold has no cap (av_sync.rs 384-397); the 8 s BUFFER_HOLD_TIMEOUT_SECS is video-only. Apply it to the audio hold too. Also the mixer kills ffplay the moment the last sound is mixed, cutting endings (lumap-sources audio/sink.rs 387-391), and a soundboard loop outlives its show (state/room_audio.rs 230-250).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
