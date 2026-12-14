---
id: audio-pulse-follows-listened-beats
title: Audio-reactive looks beat on a listened song's own beats, as the room effects now do
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/pulse.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-session/src/room/signals.rs]
depends: []
added: 2026-12-14
---
The room effects' Ear is now told the listened song's beats (room::signals::known_beat, fed in room.rs song_beat from Jukebox::heard_place and the project's beatmap), so beat_pulse lands on the real beat. The beat bus that audio-reactive generators and the Audio scope read (PulseFollower in crates/lumap-session/src/pulse.rs, fed by Editor::hear_music) still guesses beats from the level meter, so on a listened song the looks and the room can flash on different beats. Give PulseFollower the same KnownBeat (on its own clock: it counts from its born Instant) and call Ear::know before beat_pulse in PulseFollower::hear; keep follow pure (the caller passes the known beat). Done: with a listened song heard by the jukebox, AudioPulse.beat_hit rises on every listened beat (unit test with FakeEar's 120 bpm song like signals::tests::a_listened_song_puts_the_pulse_on_its_own_beats), and BEAT_GAP_LEAST still answers at most three beats a second.
