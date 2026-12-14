---
id: room-game-echo-the-room
title: Built-in room game: Echo the Room (repeat a sequence of surface flashes)
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-14
---
A memory game behind the RoomGame trait (see Light Chase in crates/lumap-core/src/arcade/chase/): the mapped surfaces light up in a growing sequence, each with its own tone (ArcadeSfx) and rumble pattern; the player repeats it by moving the cursor onto each surface and pressing the button. One more step each round; a wrong surface ends the run. Keep the look and name original (no commercial toy names or colours). Done: a GameKind variant picked from the Arcade launcher, tests in its own module.
