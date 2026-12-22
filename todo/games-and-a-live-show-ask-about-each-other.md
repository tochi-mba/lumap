---
id: games-and-a-live-show-ask-about-each-other
title: Games: a running game and a live show ask about each other before one takes the wall
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/command_bus.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/outputs.rs]
depends: [games-pause-restart-and-blackout]
added: 2026-12-22
---
Split from games-pause-restart-and-blackout, 2026-12-22, read from the code, not run. Going live leaves a running built-in game on the wall (enter_show_mode in session.rs), the game outranks the show (stage.rs), and in a live show Escape no longer ends it (shortcuts.rs and outputs.rs: only when not live). The other way round the command bus refuses a game while a show has the wall (PlayRoomGame in crates/lumap-core/src/command/meta.rs, AllowedWhenWallFree). Wanted: Go live with a game running asks 'End the game and start the show?' and starting a game live asks the same about the show; either answer is one press, and neither question ever holds up Blackout, which must work with the question open. Done: a UI test for each way in, both with B pressed while the question is open.

## Docs & ADRs to update

- docs/interactive/game-mode.md and docs/perform/go-live.md.

Note (2026-12-22, crew4-reader): Second reading: a controller can now end a game in a live show (Options, then Share held 1.5 s; game_pause.rs), where Escape on the computer cannot. Decide both together.
