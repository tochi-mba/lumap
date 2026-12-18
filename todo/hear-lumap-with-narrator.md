---
id: hear-lumap-with-narrator
title: Listen to lumap with Narrator on Windows
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/shell.rs]
depends: []
added: 2026-12-15
---

The names of the controls reach the system's screen reader since 2026-12-15 (eframe's accesskit feature). Nobody has listened yet: start Narrator, Tab through the top bar, the go-live sheet and Settings, and check it says 'Go live, button'. Note what is read twice, not at all or in the wrong order, and check the editor's frame time with Narrator running. Regenerate docs/images with render_doc_screenshots too: grey and small text changed. Done: the list of what was wrong is fixed or on the list.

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
