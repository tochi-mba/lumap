---
id: room-games-play-on-the-wall
title: Play the five new room games on a real wall and tune them
status: open
priority: 2
area: game
files: [crates/lumap-core/src/arcade/echo.rs, crates/lumap-core/src/arcade/cool.rs, crates/lumap-core/src/arcade/paint.rs, crates/lumap-core/src/arcade/beat.rs, crates/lumap-core/src/arcade/mote.rs]
depends: []
added: 2026-12-15
---

Echo the Room, Cool Wall, Paint the Room, Beat Catch and Mote Fetch were written from their rules and unit tests; nobody has seen them projected or played them with a pad. To look at (guesses, not seen faults): are the words readable and the fills not glaring on big surfaces; are the surge times, the paint's spread and the catch window right at each difficulty; do Beat Catch's notes look on the beat when the sound goes through a late speaker; does a camera-followed hand hold still enough for Echo the Room (1 s) and Mote Fetch (1.2 s). Do: play each at each difficulty through the lab or by hand, change the numbers at the top of each file, and note what was seen. Done: each game was played once alone and, where it takes two, once with two pads.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/game-mode.md` -- Game Mode lifecycle and wall ownership.
  - `docs/interactive/room-games.md` -- built-in games and player joining/controls.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
