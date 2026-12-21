---
id: placed-game-sounds-play-once
title: A placed game sound plays once while a built-in game runs
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/room_audio.rs]
depends: []
added: 2026-12-21
---
Found in game-mode-one-road (2026-12-21). /game/sound/place plays twice while a built-in game runs, through pending_sfx as well as the room mixer. Also room_audio.rs, game_sfx.rs and steps/camera.rs still call the waiting available() on the frame thread: use available_now().

## Docs & ADRs to update

docs/interactive/game-mode.md if what is heard changes.
