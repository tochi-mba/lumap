---
id: a-game-and-a-live-show-ask-who-has-the-wall
title: Games: going live over a running game, or starting one live, asks who has the wall
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-session/src/state/command_bus.rs]
depends: []
added: 2026-12-22
---
Split from games-pause-restart-and-blackout; read from the code, not run. enter_show_mode (state/session.rs) does not end or mention a running built-in game, the game outranks the show on the wall (scene_at in helpers.rs draws the game while its phase is Live), and live Escape leaves show mode and no longer stops the game (editor/shortcuts.rs). The command bus refuses the other direction, so the two ways in disagree. Wanted: the check before going live says "Room Breaker is on the wall" with "End the game and go live" and "Keep playing"; starting a game in a live show asks the same way round, from the button and from the bus. A game the show itself has on (Game Mode over Spout) is not asked about: it is the show. Done: a UI test for each direction that looks at who has the wall after each answer.

## Docs & ADRs to update

- User documentation pages: docs/perform/go-live.md, docs/interactive/game-mode.md.
- UI copy, glossary & validation: rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
