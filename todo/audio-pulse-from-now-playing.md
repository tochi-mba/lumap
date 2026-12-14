---
id: audio-pulse-from-now-playing
title: Feed the AudioPulse bus from the OS now-playing peak meter too
status: open
priority: 3
area: sources
files: [crates/lumap-session/src/pulse.rs, crates/lumap-session/src/state/editor_ops.rs]
depends: []
added: 2026-12-14
---
`Editor::hear_music` feeds `SourceSet::set_audio_pulse` from the jukebox and ambient-sound meters through the room's `Ear`. Music the computer plays outside lumap (the now-playing widget's OS peak reading) does not move audio-reactive looks yet. When a now-playing reading is live and lumap's own players are silent, add its peak as a third level in `PulseFollower::follow` (keep it pure: the caller passes the levels), with a unit test that a now-playing peak alone gives beats. Done: an audio-reactive look moves to Spotify with no show music playing.
