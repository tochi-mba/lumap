---
id: room-game-beat-catch
title: Built-in room game: Beat Catch (catch notes falling in time with the song)
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-14
---
A rhythm game behind the RoomGame trait (see Light Chase in crates/lumap-core/src/arcade/chase/): notes fall down the mapped surfaces to a catch bar in time with the playing song (its tempo and bars are already known from listen.rs); the player catches them with the paddle or a button press on the beat. Needs the song clock passed into step (a field on ArcadeInput). Done: a GameKind variant picked from the Arcade launcher, tests in its own module.
