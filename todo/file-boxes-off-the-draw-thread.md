---
id: file-boxes-off-the-draw-thread
title: Opening a file box does not hold the wall still
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-15
---

Split off live-show-looks-after-itself. Open, Save as, Add songs, Add media and the other boxes in panels/dialogs_io.rs are rfd's blocking ones on the drawing thread, and the projector windows are drawn by the same thread, so the wall stands still while a box is open (read in the code, freeze suspected, not seen on the rig). A live show opens none any more: Ctrl+S in an untitled live show saves by itself, and the live guard is told when a box is open (watchdog ForAPerson). What is left is a wall that shows the editor's picture, or the ambient scene, while somebody picks a file. Do: run each box on a thread of its own, keep what the answer is for, and take it in a later frame; say Choose a file in the box while one is open, and open no second one. FileDialogs stays a trait so the tests can script it. Done: a test with a box that is not answered for ten frames sees frames go on, and the answer is used when it comes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
