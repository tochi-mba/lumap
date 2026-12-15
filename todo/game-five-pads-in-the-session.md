---
id: game-five-pads-in-the-session
title: A third to an eighth controller really plays in the room games
status: open
priority: 1
area: game
files: []
depends: []
added: 2026-12-15
---
The games take eight players (crates/lumap-core/src/arcade/players.rs, ArcadeInput::more, take_player_rumble); the session still hands them two. The controllers work (branch todos/controllers) is to add Editor::player_aims, seven aims with index 0 for Player 2, and Editor::player_rumble.

Wanted: crates/lumap-session/src/state/game.rs puts the aims after the first into ArcadeInput::more and sends every player's rumble to their own controller, in place of the second player's only.

Done when: a test seats five fake pads and one that nobody pressed, Light Chase ends with five scores, and the idle one is in no game.
