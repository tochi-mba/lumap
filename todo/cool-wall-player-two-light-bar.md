---
id: cool-wall-player-two-light-bar
title: Cool Wall: show the heat under Player 2 on Player 2's own light bar
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/cool.rs, crates/lumap-session/src/state/game.rs]
depends: []
added: 2026-12-15
---
RoomGame::light(player) in crates/lumap-core/src/arcade/games.rs already answers for both players (Cool Wall, cool.rs), but tick_builtin_game in crates/lumap-session/src/state/game.rs only asks for player 0 and shows it on the show's one lamp. Player 2 feels the heat as rumble but does not see it. Why: in a two-pad game each player should read their own pad. Do: once a light bar can be set for one pad, send light(1) to the pad in the Player 2 seat, with the same rate limit and the blackout rule. Done: a test with two fake pads sees two different colours.
