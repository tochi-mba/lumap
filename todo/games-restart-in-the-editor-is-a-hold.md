---
id: games-restart-in-the-editor-is-a-hold
title: Games: in the editor Restart is a hold, R is not a game key, and Escape asks before it ends a game night
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs, crates/lumap-app/src/editor/panels/widgets.rs, crates/lumap-core/src/arcade/words.rs]
depends: [games-pause-restart-and-blackout]
added: 2026-12-22
---
Split from games-pause-restart-and-blackout, 2026-12-22, read from the code, not run. Decided (D3): a game restart is a hold, never the R key, which records. Done already: R does nothing in the middle of a round (tick_builtin_game in crates/lumap-session/src/state/game.rs) and a controller restarts only by a hold. Left: R still plays again once a game is over, and is taken from the recording key while a game runs. Take it out of ArcadeInput in shortcuts.rs and outputs.rs (Space and Cross already play again at the end of every game), change every 'PRESS R' in crates/lumap-core/src/arcade to 'PRESS SPACE' with the swap in Held::words, the prompts in words.rs, and the row in widgets.rs. The Restart button restarts at once while the score is 0: make it a hold of the same 1.5 s. Escape ends a whole game night at once (shortcuts.rs, outputs.rs): with rounds already counted it asks first; it never asks on the wall, and Blackout works while it asks. Done: UI tests for R recording live with a game running, the hold, and Escape on a night.

## Docs & ADRs to update

- docs/interactive/room-games.md, docs/reference/shortcuts.md (made by cargo xtask reference).
