---
id: room-game-paint-the-room
title: Built-in room game: Paint the Room (flood surfaces with your colour, most wall wins)
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-14
---
A game behind the RoomGame trait (see Light Chase in crates/lumap-core/src/arcade/chase/): each player steers a brush that floods the surface it is on with their colour a little at a time; after 60 s the player holding the most surface area (in stage units, weighed by each surface's size) wins. Works with one pad against a slow computer painter, or two pads. Done: a GameKind variant picked from the Arcade launcher, tests in its own module.
