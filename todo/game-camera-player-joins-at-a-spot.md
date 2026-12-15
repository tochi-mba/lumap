---
id: game-camera-player-joins-at-a-spot
title: "A second player with a torch or a hand joins at a marked spot on the wall"
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/game_input.rs, crates/lumap-core/src/arcade/table.rs]
depends: []
added: 2026-12-15
---
What is left of 'the camera really plays'. Done: hands are asked for, the camera opens only for the choice, an old place is forgotten, the light finder knows the game's light, a lamp that never moves plays nothing.

Wanted: while a game waits to start, a ring on the wall says 'stand here'. A hand or a light that stays in it for two seconds is a player of its own, with a colour, beside the pads. Today the camera moves Player 1's cursor. Also: look for hands 10 times a second in a game, and fall back to the light alone when one look takes over 60 ms (measure it on the weak laptop first).

Done when: a test with a pad and a light in the ring has two players, each with a cursor.
