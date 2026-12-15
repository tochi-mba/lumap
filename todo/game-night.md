---
id: game-night
title: Game night: rounds, teams and a table that stays on the wall, the next game picked from the sofa
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/beat.rs, crates/lumap-sources/src/banner/paint.rs, crates/lumap-core/src/arcade/chase/mod.rs, crates/lumap-core/src/arcade/games.rs, crates/lumap-session/src/state/room_games.rs, crates/lumap-app/src/editor/panels/steps/arcade_banner.rs]
depends: [game-everybody-in]
added: 2026-12-15
---
What is wrong: **The result is gone before it is read.** When the time is up, the next press
starts a new game: `beat.rs:237-240`, `paint.rs:186`, `cool.rs:144-148`, `echo.rs:122-126`,
`chase/mod.rs:344-348`. In Beat Catch people press on every beat, so the last press of the song
wipes the score. Fix: no press counts for 2.5 seconds after the end. Small.

The plan: Game night.

**What:** rounds, teams and a table. The result stays on the wall, the points add up over
different games, and the next game is chosen with a pad, from the sofa.
**Why the user would notice:** "one more!" without anybody walking to the laptop.
**How:** `arcade/night.rs` wraps any game: `Night { mode, round, points, names }` with Single,
Best of three, Teams (even places against odd, or drawn) and Party (a random next game that fits
the number of players and surfaces). After each round: 2.5 s in which no press counts, the
winner's colour over the whole wall for a moment, then the table. Left and right choose the next
game, Cross starts it. Points by place (3, 2, 1). Names: the colour's name, the pad's name from
C's book, or what the phone typed. The best ten for each game and difficulty are kept in the
computer's settings, not in the show, and can be cleared.
**Files:** `arcade/{night,games,words}.rs`, `state/room_games.rs`, `settings.rs`,
`arcade_banner.rs`.
**Needs:** `game-everybody-in`.
**Risk and fallback:** different games score on different scales: use only the order, never the
number.
**Done when:** a test plays three rounds of three different games with bots and gets the right
table; best scores are there after a restart.
**Size:** medium. **Value:** 5. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
