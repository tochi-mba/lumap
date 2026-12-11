---
id: ambient-sound-mixer
title: Ambient sound fades with the scene and changes level live
status: open
priority: 2
area: sources
files: [crates/lumap-app/src/editor/ambient_sound.rs, crates/lumap-sources/src/audio/player.rs]
depends: []
added: 2026-12-08
---
Each ambient sound is a looping ffplay process: it starts at full level when the scene comes and stops dead when a show takes over, and a level change restarts it. Wanted: sounds fade in and out with the scene's mix (and with blackout), level changes without a restart, and a crossfade when the part of the day changes. Likely an in-process mixer behind the AudioOut seam (decoded with ffmpeg, played through one output stream). Done: GO fades the room's sound out over the scene's leave time, never a click.
