---
id: game-make-your-own
title: Make your own game: one sentence with gaps, and the wall plays it while you choose
status: open
priority: 3
area: game
files: []
depends: [game-everybody-in, game-night]
added: 2026-12-15
---
The plan: Make your own game.

**What:** a game written as one sentence with gaps. "**Everyone** must **touch** the **lit
surface**. A new one lights **every 2 seconds**. **Red ones** cost **a life**. Most points in **60
seconds** wins." Each bold part is a menu, and the wall plays it while you choose.
**Why the user would notice:** a child invents a game before dinner and the family plays it after.
**How:** `GameRules` in the project (`[[game.own]]`, all optional, so no change of format
version): goal (touch, stay off, hold, collect in order, press on the beat), which surfaces (all,
by role, chosen by tapping them), how one lights (random, in turn, with the song), what hurts, the
end (time, points, last one standing), and colours from the player list. `arcade/own.rs` is one
more `RoomGame` that reads those rules on the same `Table`. Six starting points: Whack, The floor
is lava, Treasure order, Relay, Keep away, On the beat. Saved with the show, it becomes a tile
with the name you gave it. A rule that cannot be won is said at once ("No surface is ever safe").
**Files:** `lumap-core/src/project/`, `arcade/own.rs`, `panels/steps/own_game.rs`,
`docs/interactive/room-games.md`.
**Needs:** `game-everybody-in`, `game-night`.
**Risk and fallback:** too many menus. Never more than one sentence of six gaps; everything else
is a starting point.
**Done when:** Light Chase can be written as a sentence and a bot plays it to the end; a test
makes every allowed sentence and none hangs.
**Size:** large. **Value:** 4. **Sure:** 3.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
