---
id: game-camera-player-joins-at-a-spot
title: "A second player with a torch or a hand joins at a marked spot on the wall"
status: open
priority: 3
area: game
files: [crates/lumap-session/src/state/game_input.rs, crates/lumap-core/src/arcade/table.rs]
depends: []
added: 2026-12-15
---

What is left of 'the camera really plays'. Done: hands are asked for, the camera opens only for the choice, an old place is forgotten, the light finder knows the game's light, a lamp that never moves plays nothing.

Wanted: while a game waits to start, a ring on the wall says 'stand here'. A hand or a light that stays in it for two seconds is a player of its own, with a colour, beside the pads. Today the camera moves Player 1's cursor. Also: look for hands 10 times a second in a game, and fall back to the light alone when one look takes over 60 ms (measure it on the weak laptop first).

Done when: a test with a pad and a light in the ring has two players, each with a cursor.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-game-camera-player-joins-at-a-spot.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
