---
id: room-game-mote-fetch
title: Built-in room game: Mote Fetch (throw a ball the pet runs for along the ledges)
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-14
---
A calm game behind the RoomGame trait (see Light Chase in crates/lumap-core/src/arcade/chase/): the player aims and throws a ball across the mapped surfaces; the pet (the mote the room already has) runs for it along the surfaces' top edges and brings it back. Score is fetches in a row without the ball leaving the stage. Done: a GameKind variant picked from the Arcade launcher, tests in its own module.
