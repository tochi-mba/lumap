---
id: game-the-room-is-the-level
title: The room is the level: Mote runs along your real shelf and the bricks sit round your real picture
status: open
priority: 2
area: game
files: [crates/lumap-session/src/state/game_dev.rs, crates/lumap-session/src/state/room_games.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-15
---
The plan: The room is the level.

**What:** Mote runs along your real shelf, bricks sit round your real picture frame, the light of
Light Chase hides behind your real lamp.
**Why the user would notice:** the game is about this room. Move the vase and the level changes.
**How:** lumap already works it out for engines. `stage_kit_for_engines` (`state/game_dev.rs:187`)
adds the ledges, lips, corners and clutter of each scan; `start_room_game` uses the bare
`build_stage_kit`. Use the full one (not when a game has only one surface). Then:
- `table.rs`: `ledges` and `keep_dark` beside `zones`. Nothing is ever drawn over clutter.
- `mote.rs:find_ledges`: scanned ledges with a score of 0.5 or more, then surface tops.
- Room Breaker: the ball bounces off ledges, and portals open at corners.
- Light Chase: the light may run along an outline and go out behind an object.
- No mapped surface: the best places in `safe_map` before the three made-up panels (`OWN_PANELS`).
**Files:** `state/room_games.rs`, `arcade/{table,mote,mod}.rs`, `arcade/chase/`. **Needs:** a
scan; without one all stays as it is.
**Risk and fallback:** a wrong ledge in the air: the join screen draws the level first, and "Use
only my surfaces" turns it off.
**Done when:** a test kit with one ledge and no surface has Mote running on it; a render over a
saved scan shows nothing on clutter.
**Size:** medium. **Value:** 5. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
