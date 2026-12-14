---
id: room-signals-known-tempo
title: Room effects' beat follows the song's measured tempo, not only the level meter
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/room/signals.rs, crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-14
---
LiveSignals' beat_pulse and bpm come from room::signals::Ear, an onset follower on the songs' and ambient sound's level meters (Jukebox::levels, AmbientSound::levels), read in Runtime::sync. When a song was listened to (lumap_sources::audio::listen::Heard has bpm, beats and bars) and the jukebox is playing it, the beats are known exactly: hand them to the Ear (e.g. Ear::set_beats(times, now)) so beat_pulse lands on the real beat and bar_energy follows the song's bars. Wait until the jukebox has moved onto the audio mixer (another worker's change) and read the beats through what it then makes public. Done looks like: with a listened song playing, beat_pulse peaks within a frame of each listened beat (test with FakeEar's steady 120 bpm).
