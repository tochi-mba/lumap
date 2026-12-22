---
id: games-pause-restart-and-blackout
title: Games: the R and Escape keys stop reaching past the game's own rules
status: open
priority: 1
area: game
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs]
depends: []
added: 2026-12-22
---
What is left of the games audit of 2026-12-22. Done already: Options / Start on any player's controller, /game/pause and Pause game hold the game still and the wall says who did; starting again is a hold (Options, Restart); a blackout stops the clock until 3 s after the light is back; a quiet phone is counted down on the wall and can be played on without. All of it is in crates/lumap-session/src/state/game_pause.rs and phone_wait.rs.

The key layer was another crew's while that was made, so these are open:

1. R. The session drops a restart that comes from a key (tick_builtin_game in state/game.rs sets input.restart from phone_restart alone), so R clears no score, but the two key readers still consume R while a game runs, so R does nothing at all there. Remove `let restart = i.consume_key(egui::Modifiers::NONE, egui::Key::R);` and the `restart` field from the ArcadeInput in handle_shortcuts (shortcuts.rs) and in the projector windows (outputs.rs, also `|| restart` in the `if` under it). Then R has to record as D3 says: in shortcuts.rs, `if game_active { if k.help {..} return; }` returns before `if k.record { self.record_key(now); }`, and read_keys is told `game_active`: let `record` through both. Done: a UI test presses R in a game and a recording is asked for, with the score kept (r_never_clears_a_games_score_and_restart_is_a_hold in ui_tests/game_tests.rs holds the second half).
2. Escape ends a whole game night without asking (shortcuts.rs `if !live && game_active && !self.editor.tool_stage_active() { self.editor.stop_builtin_game(); }`, and the same in outputs.rs). With a score or a night's points to lose, the first Escape pauses the game (pause_builtin_game(true)) and says "Press Escape again to end the game"; the second ends it. End the game and Stop game (arcade_banner.rs, steps/game.rs) then take the same hold-or-ask as Restart (arcade_banner::restart). Done: a UI test for each.

## Docs & ADRs to update

- User documentation pages: docs/interactive/game-mode.md, docs/interactive/room-games.md, docs/reference/shortcuts.md (from SHORTCUTS in panels/widgets.rs; `cargo xtask reference`).
- UI copy, glossary & validation: rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
