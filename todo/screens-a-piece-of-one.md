---
id: screens-a-piece-of-one
title: Idea: cut a piece out of a screen and put it elsewhere, such as a game's map on the cupboard
status: open
priority: 3
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-core/src/project/mod.rs]
depends: [screens-card-for-several]
added: 2026-12-15
---

An idea, not asked for. The game is on the wall and its map sits in a corner, too small to read. Or
only the steps of a recipe page belong over the worktop, not the adverts.

What: on a screen's small picture, **Cut out a piece**: draw a box, name it ("Map"), choose the
surface; it is outlined before the press. Both surfaces read one capture; the piece is an ordinary
surface crop (`set_crop`).

Edges:
- The window changes its shape: the box is kept in parts of the window, and the card says "The
  window changed: check the piece".
- The piece is enlarged: capture at the size the larger of the two needs, and say when it is coarser
  than its surface.
- Covering a screen covers its pieces. Taking the big one off asks: **Both** or **Only this**.

Done when: one fake window feeds two surfaces with two crops from one capture, and covering hides
both.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-a-piece-of-one.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
