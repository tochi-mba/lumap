---
id: push-to-wall-does-not-fade
title: Push to Wall (Fade) puts the changes on the wall at once: fade them, or drop the word
status: open
priority: 2
area: editor
files: [crates/lumap-session/src/state/stage.rs, docs/get-started/top-bar.md]
depends: []
added: 2026-12-15
---

Hold Wall, change something, press Push to Wall (Fade): the new picture appears at once. push_to_wall_fade in crates/lumap-session/src/state/stage.rs only writes last_push_fade_at, which nothing but a test reads. Wanted: the held picture crosses over to the new one in about a second on every projector (the oracle and the shader alike), or the button loses its (Fade). Done when a test sees the wall half way between the two pictures, and docs/get-started/top-bar.md, Hold Wall, says it fades (today it says only that the changes go on the wall).

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/top-bar.md` -- already named in task; update behavior and examples to match final code.
  - `docs/developers/game-kit.md` -- stage.json / starter kit schemas and workflow.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
