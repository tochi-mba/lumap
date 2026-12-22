---
id: games-a-lost-phone-is-said-on-the-wall
title: Games: a phone that goes quiet is waited for on the wall, and can be played on without
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/player_seats.rs, crates/lumap-session/src/state/game_players.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs]
depends: [games-pause-restart-and-blackout]
added: 2026-12-22
---
Split from games-pause-restart-and-blackout, 2026-12-22, read from the code, not run. A phone quiet for 3 s pauses the game for everybody and only the status line says why (check_phone_heartbeats in player_seats.rs); the banner shows a bare 'Game paused'. Resume is undone on the next tick for up to 20 s, because pause_builtin_game(false) leaves both paused_by_phone_timeout and the old heartbeat. Wanted: the wall says "Waiting for Sam's phone - 10 ... or hold Cross (A) to play on without", counting down to the 20 s after which the seat is given back; a Play without button in the banner; and playing on without gives that seat back at once, so Resume sticks. The waiting for a lost controller in game_players.rs already does all of this (AwayPlayers, say_on_the_wall, play_on_without): use the same path. player_seats.rs is at 1000 lines, so split it first. Done: a session test in which a phone goes quiet, the wall names it, Resume plays on and stays playing, and a blackout during the wait still holds the game (game_pause.rs).

## Docs & ADRs to update

- docs/interactive/players.md (Phones as players).
