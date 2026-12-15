---
id: game-sound-that-plays-along
title: Every game has a pulse that grows towards the end, and a voice for each player
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/game_sfx.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-core/src/arcade/types.rs, crates/lumap-session/src/state/game.rs]
depends: []
added: 2026-12-15
---
What is wrong: **Sounds swallow each other.** The same effect within 35 ms plays once, and the
fifth sound cuts the first (`game_sfx.rs:20-21`, `:516-553`). Two people catching at once hear one
catch. Volume, mute and where it plays are forgotten when lumap closes. Fix: debounce per player,
12 voices, and keep the three settings with the computer's settings.

The plan: Sound that plays along.

**What:** every game has its own quiet pulse that grows as the end comes near, a three-note count
in, a tune for the winner, and a voice for each player. If your music is playing, it dips for the
big moments and the game's pulse stays out.
**Why the user would notice:** with your eyes closed you know that the round is nearly over.
**How:** loops made in code as the effects are now (nothing to licence), in the key of Echo's six
notes, so that everything fits. Played through lumap's own mixer, at the song's tempo when there
is one (`HeardBeat`). Each player's effects move by a fifth of the scale, so two catches at once
sound like two. 12 voices, and 35 ms per player. A dip of 6 dB for at most 1.5 s on the song's
channel. Volume, mute and route are kept.
**Files:** `lumap-sources/src/{game_sfx,audio/mixer}.rs`, `arcade/types.rs`, `state/game.rs`.
**Needs:** nothing.
**Risk and fallback:** it gets on people's nerves: pulse off is one click, and off in Echo the
Room, where the notes are the game.
**Done when:** two catches in the same frame give two sounds in the test output; the song is back
at its level after the dip; nothing plays in a blackout.
**Size:** medium. **Value:** 3. **Sure:** 4.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.
