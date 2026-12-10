---
id: game-audio-osc-bridge
title: Stream live BPM, beat pulses, and band energy over Vision OSC to games
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/jukebox.rs, examples/unity-starter/LumapVisionOsc.cs]
depends: []
added: 2026-12-10
---
Reuse lumap's active music/jukebox beat tracker when `game.enabled && game.stream_vision` is on to stream `/lumap/audio/bpm`, `/lumap/audio/beat`, and normalized `/lumap/audio/bands` (`bass`, `mid`, `high`) over UDP OSC on `osc_port`, with matching UnityEvents on `LumapVisionOsc` so projection-mapped games react cleanly to the room's soundtrack. Done: unit tests for beat OSC emission and updated `LumapVisionOsc.cs` listeners.
