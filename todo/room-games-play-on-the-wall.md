---
id: room-games-play-on-the-wall
title: Play the five new room games on a real wall and tune them
status: open
priority: 2
area: game
files: [crates/lumap-core/src/arcade/echo.rs, crates/lumap-core/src/arcade/cool.rs, crates/lumap-core/src/arcade/paint.rs, crates/lumap-core/src/arcade/beat.rs, crates/lumap-core/src/arcade/mote.rs]
depends: []
added: 2026-12-15
---
Echo the Room, Cool Wall, Paint the Room, Beat Catch and Mote Fetch were written from their rules and unit tests; nobody has seen them projected or played them with a pad. To look at (guesses, not seen faults): are the words readable and the fills not glaring on big surfaces; are the surge times, the paint's spread and the catch window right at each difficulty; do Beat Catch's notes look on the beat when the sound goes through a late speaker; does a camera-followed hand hold still enough for Echo the Room (1 s) and Mote Fetch (1.2 s). Do: play each at each difficulty through the lab or by hand, change the numbers at the top of each file, and note what was seen. Done: each game was played once alone and, where it takes two, once with two pads.
