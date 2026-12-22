---
id: games-pause-restart-and-blackout
title: Games: a pause everyone can press, Restart is a hold and never the R key, and Blackout stops the clock
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/game_pause.rs, crates/lumap-app/src/editor/ui_tests/game_pause_tests.rs]
depends: []
added: 2026-12-22
---
Written, not built or run: Options (Start) pauses for any player and the wall says who; pressed again
it goes on, held it starts again, and Share (Back) held ends the game; a blackout holds the game still
(the show's music plays on) and nothing in the game can go on in it or end it; `/game/pause` and
`/game/resume` over OSC, MIDI and a Full remote; R no longer restarts in the middle of a round
(decided, D3: a game restart is a hold, never the R key). Touches the blackout, so a second person
reads it before it lands.

Left here: build it, run its tests, and check it by hand and on the rig as
`docs/plans/untested/games-pause-restart-and-blackout.md` says. The rest of the audit of 2026-12-22 is
in `games-a-lost-phone-is-said-on-the-wall`, `games-and-a-live-show-ask-about-each-other`,
`games-pause-button-on-the-phone` and `games-restart-in-the-editor-is-a-hold`. The Blackout key with a
dialog open or a field focused is `blackout-always-works`.

## Docs & ADRs to update

- Done in the change: docs/interactive/room-games.md, docs/interactive/game-mode.md,
  docs/reference/osc.md, docs/reference/shortcuts.md. Left: `cargo xtask docs` for the site pages.

Note (2026-12-22, crew4-games-pause-restart-and-blackout): Written 2026-12-22, not built or run: see docs/plans/untested/games-pause-restart-and-blackout.md
