---
id: game-hold-that-shape
title: Hold that shape: the wall shows an outline and you fill it with your shadow
status: open
priority: 2
area: game
files: [crates/lumap-vision/src/shadow_moment.rs, crates/lumap-core/src/arcade/games.rs, crates/lumap-core/src/arcade/words.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/state/room_games.rs]
depends: []
added: 2026-12-15
---
The plan: Hold that shape.

**What:** a game for bodies. The wall shows an outline, the music counts 3, 2, 1, and you make
your shadow fill it. Alone, two at once, or a whole group for a big one.
**Why the user would notice:** no controller at all, and everybody in the room laughs, also those
who only watch.
**How:** a new `RoomGame`, `arcade/pose.rs`, fair with **any** late camera, because it judges one
moment. The session keeps the last two seconds of shadow pictures with their times
(`lumap-vision/src/shadow.rs`, through the scan to the wall). At the count the game asks for the
picture from that moment, waits for it, and shows your own shadow laid over the outline with the
score: how much is filled, less what spills over. Shapes: 20 outlines drawn by us, easy to hard,
scaled to the player's size, which is measured in the first round. Two players: left half and
right half. A child and an adult each get their own size.
**Files:** `arcade/pose.rs`, `games.rs`, `words.rs`, `room/shadows.rs`, `state/room_games.rs`.
**Needs:** a camera and a scan. Without them the tile is grey and says what is missing.
**Risk and fallback:** shadows are faint in a lit room: try the light first ("Make the room
darker") with a pool of plain light. Nothing is stored; the pictures are gone after two seconds.
**Done when:** a test with a made shadow gives a full score at delays of 0, 0.3 and 1.5 s and a
low one for another shape.
**Size:** medium. **Value:** 5. **Sure:** 3.

Paths: `arcade/` is crates/lumap-core/src/arcade/, `state/` is crates/lumap-session/src/state/,
`panels/` is crates/lumap-app/src/editor/panels/. Read from the code on 2026-12-15 before the
games and the controllers work was merged, not run: line numbers may have moved, so look for the
function's name.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** `arcade/pose.rs` does not exist yet. A built-in game is a `RoomGame` and an entry in `GameKind` (crates/lumap-core/src/arcade/games.rs; `GameKind::build` makes it). Its tile is on the Game card (crates/lumap-app/src/editor/panels/steps/game.rs, 601 lines: put new UI in a file of its own). `every_built_in_game_has_a_tile_that_plays_it` (crates/lumap-app/src/editor/ui_tests/game_tests.rs) will ask for the tile. "Make the room darker" was not found by grep in crates/: those words are new.

**On the wall:** a bright outline (a star, a teapot, a letter) two pixels of the scan wide or more, on a wall lit with plain soft light so a body throws a shadow. Big digits 3, 2, 1 with three clicks, then the outline holds for one second. Then your own shadow is laid over the outline in a second colour, with the share filled as a number and a word ("Nearly", "Perfect"). A round is about ten seconds; a game is ten shapes and ends on a table of the scores. With music the count is on the beat; with none it is one a second. Nobody in the light for 30 s: the game waits on its first screen.

**UI/UX:**
- Where: Interactive workspace, Game card, a tile named "Hold that shape" with "1 or 2 at once, or a whole group" under it. Its picture: an outline half filled by a shadow.
- Without a camera or a scan the tile is greyed and says on the tile which is missing: "Needs a camera" or "Needs a scan of this wall", with the button that leads there (the camera card, or Scan in the Rig workspace).
- First screen on the wall, before the first shape: "Stand in the light. Face the wall, not the projector." This is also the safety rule: nobody is asked to turn and look into the lens.
- Shadow too faint: on the wall "I cannot see your shadow" and on the card "Make the room darker, or stand closer to the wall", with **Try again**. Camera stopped: the game pauses and the card says so, with **Stop game**.
- "Nothing is saved: the pictures are gone after two seconds" is on the tile's hover text and in the guide. No picture of a person is written to disk or sent to a phone.
- Stop is the card's `Stop game` (Esc), as for every game. Blackout still works while it runs. Nothing of the editor is drawn on the wall.
- Phone remote: the phone's Game tab starts and stops it the way it does the other games; check how that tab gets its list before adding anything.
- Every new control has a spoken name; the score is said in words and a number, never by colour alone.

**Safety:** the plain light is never full white (hold it under about 70 % and warm); the count changes once a second, so far under three flashes a second; the result does not flash.

**Frame time:** 8 ms a frame. The shadow is compared only once a round, off the frame's thread; the frame itself draws an outline and a picture. Measure the game's `step` and draw over 600 frames at 960x540 in a release build and give the median and the worst in the pull request.

**Done looks like, besides the test above:** a UI test finds the tile by name, sees it greyed with its reason when there is no camera, and plays a round with a fake shadow through the Game card; the guide (docs/interactive/each-game.md, docs/interactive/room-games.md) has the game; CHANGELOG.md has a line.

**What is left, in order** (rewritten 2026-12-22 from reading the code, nothing run):
1. Written, not built: `lumap-vision/src/shadow_moment.rs`. `ShadowMemory` keeps the last two
   seconds of shadow masks by when each picture was taken and answers `at(moment)` with not yet,
   missed, or the shadow; `fit(shadow, shape)` gives filled, spilled and a score of 0 to 100. Its
   test plays delays of 0, 0.3 and 1.5 s. Nothing calls it yet, so no person can reach the game.
2. The light and the wiring. **Built and reviewed before it lands, never written first**: it puts
   light on people. Look first at the pool that is there (`shadowplay::pool`, 0.3 bright, black at
   every edge); a brighter one, up to the 70 % above, is a new light on people. Then:
   - `Runtime::shadow_watchers` and `watches_shadows` (crates/lumap-session/src/room.rs) know only
     room effects, so the camera looks for no shadows while a game runs: the game has to ask.
   - `shadows::from_camera` (room/shadows.rs) already carries a mask to the wall. Push each new one
     with `Seen::taken_secs`, the worker's clock; the count's moment is an `Instant`, so set the two
     against each other with `Seen::taken`. `clear()` the memory on stop and when the camera stops,
     and stop waiting then too: with no new picture `at` says not yet for ever.
   - `taken_secs` is the arrival time less the delay only when `Seen::delay_known`. With an unknown
     delay it is the arrival time, so a late camera would be judged on the wrong moment: do not
     score, say that the camera's delay has to be measured first.
   - `taken_secs` steps back when the delay is estimated anew and grows by more than the time
     between two pictures (`vision_clock.rs`). `push` then forgets everything and that round is
     missed. Hold one delay for a round, or let `push` drop only the pictures dated later.
3. The game (`arcade/pose.rs`), its tile, its words (`arcade/words.rs`; `widget/words.rs` is the
   text widget and has no part in this) and five outlines, for one player. `ArcadeInput` carries no
   picture, so `RoomGame` needs a way to ask for a moment and be given the answer. The outlines go
   through `Distance::polygon_mask`. A new `GameKind` also goes into `GameKind::ALL`, which the
   Game card, the palette and the lab list, so add it only when step 2 is in: before that the tile
   would start a game that cannot be played.
4. Two players, the group shape, and the other fifteen outlines.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-game-hold-that-shape.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, w4/game-hold-that-shape): Written 2026-12-22, not built or run: see docs/plans/untested/game-hold-that-shape.md
