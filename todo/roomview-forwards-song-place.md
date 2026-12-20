---
id: roomview-forwards-song-place
title: A look shown through a room view keeps the song's beat
status: open
priority: 3
area: library
files: [crates/lumap-session/src/room_view.rs]
depends: []
added: 2026-12-20
---
RoomView passes the music pulse and the hour on to the source it wraps, but not set_song_place or set_audio_bands, so a look with beats_per_cycle shown through a room view runs at its own speed. Done when a test gives a wrapped look a song place and sees its phase follow the beats.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.
