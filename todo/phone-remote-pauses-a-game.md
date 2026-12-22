---
id: phone-remote-pauses-a-game
title: Phone remote: a Pause button in the game, and the page says why the game waits
status: open
priority: 2
area: game
files: [crates/lumap-control/assets/remote-play.js, crates/lumap-control/assets/remote.html, crates/lumap-session/src/state/control_batch7.rs]
depends: []
added: 2026-12-22
---
Split from games-pause-restart-and-blackout. The Full remote may already set /game/pause (1 pauses, 0 goes on; RemoteRole::may_set in web/roles.rs lets that link set everything), but the page has no button for it, a player's or guest's link may not set it, and RemoteGame (build_remote_game_state) does not say that the game is paused, who paused it, or that a blackout holds it. Wanted: Pause / Go on beside Restart game for the owner's phone and for every phone with a seat, the words the wall says shown on the page, and the player's name ("Sam's phone") in place of "Phone 1" once phones have names. Done: a page test in tests/remote/ and a role test that a guest with no seat is refused.

## Docs & ADRs to update

- User documentation pages: docs/interactive/phone-remote.md, docs/interactive/players.md.
- UI copy, glossary & validation: rebuild `site/`.
- Architecture Decision Record (ADR / Plans): none expected.
