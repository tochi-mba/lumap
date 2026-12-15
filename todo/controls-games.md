---
id: controls-games
title: Arcade: your own game can be disconnected where it was connected, and a restart does not throw a good score away
status: open
priority: 2
area: game
files: [crates/lumap-app/src/editor/panels/steps/game.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs, crates/lumap-app/src/editor/panels/steps/game_dev_ui.rs, crates/lumap-app/src/editor/panels/steps/game_kit.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
| Where | Now | Should be |
| --- | --- | --- |
| game.rs:220-229 | "Connect your own game": one press turns Game Mode on, then the button greys itself; its off switch is in the closed fold "For game developers" | Moves into that fold, as `toggle` "Show my own game (Spout)": on and off with the same press, and what it is waiting for beside it |
| game.rs:63, arcade_banner.rs:23,134 | "Stop game", "Exit to wall", "Esc stop" | "End the game" in all three |
| game.rs:70, arcade_banner.rs:19 | "Restart game", "Restart": at once, also from any phone that may play | With a score above 0 the button becomes "Start again? Score 1240 is lost" for 3 seconds and the second press does it |
| arcade_banner.rs:116 | Frameless "Mute SFX", on means silence | `toggle` "Game sounds", on means you hear them |
| game.rs:242 | Sound slider without its number | Per cent |
| arcade_banner.rs:15,17 | "Pause game" / "Resume game": right, the words say the next press | Keep |

With two controllers: the waiting line ("Waiting for ...", "Play without ...") is good; keep it.

Done when: a test connects and disconnects an outside game from the same control, starts Room Breaker with
two fake controllers, presses restart once by mistake and still has its score.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
