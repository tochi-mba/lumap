---
id: room-effects-beat-at-most-three-a-second
title: The room effects' own ear answers four beats a second: hold it to three like the looks
status: open
priority: 1
area: music
files: [crates/lumap-session/src/room/signals.rs, crates/lumap-session/src/room/listening.rs]
depends: []
added: 2026-12-22
---
What is wrong (read from the code 2026-12-22, not run). The looks' beat has one gate at three a second (crates/lumap-session/src/pulse.rs). The room effects have an `Ear` of their own in crates/lumap-session/src/room/signals.rs: its `BEAT_GAP_LEAST` is 0.25 s, four a second, and a known beat (`Ear::know`: a listened song up to 480 a minute, or the live ear through room/listening.rs, whose place in the beat can jump at a tempo snap) is not gated at all. Every effect that reads `beat_pulse`, `raw_beat` or `audio_drive` can be driven past three rises a second. `bar_energy` steps at a listened song's bar lines too. Found while doing pulse-beats-never-faster-than-three-a-second.

Done when: `LiveSignals` gets its beat through the same gate as the looks (move `BeatGate` and `EasedBass` where both can use them, no second copy), without changing how the ear tells the tempo from its gaps, with tests through `Runtime::listen`. Light and people: built, tested and read by a second agent before it lands.

## Docs & ADRs to update

- docs/design/room-effects.md if it says how the beat is kept; CHANGELOG.md.
