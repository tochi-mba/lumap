---
id: game-keyboard-and-pads-apart
title: The keyboard and the first controller are two players when two play
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---

Split from 'everybody in'. Keys, the touchpad, a phone and the first controller are all merged into Player 1 (crates/lumap-session/src/state/game_input.rs), so two people with one controller and one keyboard cannot play against each other.

Wanted: from the second one on, each is a player of their own: the first to press is Player 1, the next that presses Player 2. One person who uses both stays one player until another press comes while the first is held or within a moment of it; say the rule in docs/interactive/room-games.md. Every way of steering moves at one speed, and pressing while pointing does not make the cursor jump in a game of two.

Done when: a test plays Light Chase with keys against one pad and both have a score of their own.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
