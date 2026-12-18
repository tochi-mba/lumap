---
id: game-hold-that-shape
title: Hold that shape: the wall shows an outline and you fill it with your shadow
status: open
priority: 2
area: game
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-core/src/arcade/games.rs, crates/lumap-sources/src/widget/words.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/state/room_games.rs]
depends: [catch-a-still-shadow]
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

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-game-hold-that-shape.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
