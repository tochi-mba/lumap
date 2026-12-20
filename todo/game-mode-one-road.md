---
id: game-mode-one-road
title: Game Mode turns on whole from OSC and from the bus, or says no
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/game.rs]
depends: []
added: 2026-12-20
---
OSC /game/enabled 1 sets the flag and never opens the Spout receiver (control.rs 122-126, game.rs 866-885); the bus ToggleGameMode in show mode dismisses ambient, says on, and changes nothing (game.rs 806-838). One function for flag, stage owner and sync_game_source, called from both, that works live or refuses plainly. Also: the first placed game sound over OSC blocks the draw thread on ffplay -version (game_dev.rs 394-395, 449-450, two static mixers; nan and inf pass the parse).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
