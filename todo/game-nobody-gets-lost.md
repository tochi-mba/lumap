---
id: game-nobody-gets-lost
title: A flat battery pauses the game: 'Blue is away', then on with Blue, with somebody else or without
status: open
priority: 1
area: game
files: [crates/lumap-session/src/state/game.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs]
depends: []
added: 2026-12-15
---
The plan: Nobody gets lost.

**What:** when a playing pad or phone goes away, the game holds still and the wall says "Blue is
away". It goes on when Blue is back, when somebody else presses to take over Blue's place, or when
anyone holds Cross to play on without.
**Why the user would notice:** a flat battery is a pause for a drink, not a lost round.
**How:** in `tick_builtin_game`, a player missing for 0.4 s sets `Hold::Away(player)`, a pause
with a reason, separate from the host's pause. Let in again by the same id, or by a key with no
place. After 30 s the wall offers "Play on without Blue". The last pad gone: hold, and say it in
the status line too. Freeze `SeatKeeper::move_up` while a game runs, and keep `slot:` pads' seats
as well during one. A low battery is told at the join screen, before the round. A count of 3
before play goes on. A show that runs a game by itself plays on without the missing player after 5
s.
**Files:** `state/{game,roster,pad_seats}.rs`, `arcade/lobby.rs`, `arcade_banner.rs`. **Needs:**
works for two players before `game-everybody-in`.
**Risk and fallback:** a pad with a bad link pauses again and again: after three times in a
minute, play on without and say why.
**Done when:** tests drop, return, take over and play on; pulling the battery on the wall gives
the message in half a second.
**Size:** medium. **Value:** 5. **Sure:** 5.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
