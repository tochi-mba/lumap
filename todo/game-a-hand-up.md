---
id: game-a-hand-up
title: Whoever is behind gets help they can use when they like, so a child and a gamer both want another round
status: open
priority: 3
area: game
files: [crates/lumap-app/src/editor/panels/steps/game.rs]
depends: [game-everybody-in]
added: 2026-12-15
---
The plan: A hand up.

**What:** whoever is behind gets a help button that comes back over time: a wider brush, a second
life, a light that waits. They choose when. The next round starts a little easier or harder for
each person.
**Why the user would notice:** a child and a gamer both want another round.
**How:** `arcade/handicap.rs`: an amount from 0 to 1 per player, moved by 0.15 after a round by
how far apart the places were. It changes only what a player can do (reach, brush, lives, the
beat's window), never their speed and never the score. The help is charged by being behind, used
with Triangle or Y or a button on the phone, and seen by all as a ring round the cursor. It makes
a comeback possible and does not promise one. Off in one click for people who want none. Alone,
the same number follows the last five rounds, in place of a difficulty that restarts the game.
**Files:** `arcade/{handicap,table,cool,paint,beat}.rs`, `chase/`, `panels/steps/game.rs`.
**Needs:** `game-everybody-in`.
**Risk and fallback:** it feels like cheating if hidden, so it is always shown.
**Done when:** in 1000 bot games a player half as good wins between 25 and 40 in 100; with it off,
the old numbers.
**Size:** medium. **Value:** 4. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
