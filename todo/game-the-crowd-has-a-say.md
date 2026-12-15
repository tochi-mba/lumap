---
id: game-the-crowd-has-a-say
title: Phones that are not playing vote on what happens next and cheer
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/games.rs]
depends: [phones-as-players]
added: 2026-12-15
---
The plan: The crowd has a say.

**What:** phones that are not playing are the crowd. Every ten seconds they choose between two
things: which surface heats next, which colour gets the help, fast or slow. A cheer makes the
wall's edge glow.
**Why the user would notice:** twenty guests and two controllers, and nobody is bored.
**How:** a phone that joins when the places are full, or taps "Watch", gets the Crowd role: two
big buttons and a heart, one vote a round, one cheer a second. The game offers the two choices
(`RoomGame::crowd_choice() -> Option<[Choice; 2]>`) and takes the winner, so the crowd can never
do what the game would not allow, and never picks who wins. The two choices are on the wall with a
bar that moves. No votes: the game decides.
**Files:** `lumap-control/src/web/`, the phone page, `arcade/{games,cool,beat}.rs`, `chase/`.
**Needs:** `phones-as-players`.
**Risk and fallback:** many phones on a weak laptop: count votes in the server and tell the game
ten times a second, and test with 50 fake phones first.
**Done when:** 50 fake phones vote and the frame time does not change; a tie and no vote both
work.
**Size:** medium. **Value:** 4. **Sure:** 3.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
