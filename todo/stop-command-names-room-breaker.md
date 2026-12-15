---
id: stop-command-names-room-breaker
title: Stopping any built-in game is called Stop Room Breaker
status: open
priority: 3
area: game
files: [crates/lumap-core/src/command/meta.rs, crates/lumap-app/src/editor/panels/command_palette.rs]
depends: []
added: 2026-12-15
---
Seen in code: the command that stops the running built-in game has the title 'Stop Room Breaker' in crates/lumap-core/src/command/meta.rs, and the palette entry in crates/lumap-app/src/editor/panels/command_palette.rs says the same, although it stops whichever of the seven games runs. Someone playing Echo the Room who types 'stop' is offered to stop a game they are not playing. Do: call it 'Stop game' (or put the running game's title in the palette entry) and change the tests and docs that name the old title. Done: no label for stopping or restarting names a game that is not running.
