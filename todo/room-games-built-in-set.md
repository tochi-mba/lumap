---
id: room-games-built-in-set
title: More built-in room games than Room Breaker, made for real walls
status: open
priority: 2
area: game
files: [crates/lumap-core/src/arcade/mod.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-session/src/state/game.rs]
depends: []
added: 2026-12-14
---
Room Breaker is the only built-in game. Give the arcade a small Game trait (step(input, dt), draw onto the mapped surfaces, sfx and rumble events) and a picker, then add games that use what only a mapped room has, one change per game: (a) Light Chase: a light runs across the surfaces and the player chases it with a cursor; the pad buzzes harder the closer it is; two pads race. (b) Floor is Lava for walls: surfaces heat up in turn, move the cursor to a cool one before the timer; the lightbar shows heat. (c) Paint the Room: each player floods surfaces with a colour, most wall wins after 60 s. (d) Simon of the Room: surfaces flash a sequence with a rumble pattern each, repeat it by pointing. (e) Mote Fetch: throw a ball the pet runs for along the ledges. (f) Beat Catch: notes fall to the bar in time with the playing song (the tempo is already known). Start with the trait and Light Chase. Split a task per further game when this one is taken.
