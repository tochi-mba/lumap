---
id: room-game-cool-wall
title: Built-in room game: Cool Wall (surfaces heat up in turn, get to a cool one)
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-14
---
A second game behind the RoomGame trait (crates/lumap-core/src/arcade/games.rs, see Light Chase in arcade/chase/): the mapped surfaces heat up one after another (glow from amber to red), and the player moves the cursor onto a cool one before the timer runs out; a surface that goes red with the cursor on it costs a life. The controller's light bar shows the heat under the cursor. Two pads: last one standing. Add a GameKind variant, a tile and a Play button come with it. Done: picked from the Arcade launcher and played the way Room Breaker is, with tests in its own module.
