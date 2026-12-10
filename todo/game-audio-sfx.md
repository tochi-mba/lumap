---
id: game-audio-sfx
title: Synthesize low-latency game sound effects for Room Breaker
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/mod.rs, crates/lumap-app/src/editor/state/game.rs, crates/lumap-app/src/editor/jukebox.rs]
depends: []
added: 2026-12-09
---
Emit discrete sound events (paddle bounce, brick break, portal warp, boss door unlock, wave clear, life lost) from `RoomBreaker::step` and play short synthesized tones or bundled WAV cues alongside the show's audio output without blocking the 60 fps render loop. Done: event queue unit-tested in `lumap-core` and audio playback wired cleanly in `lumap-app`.
