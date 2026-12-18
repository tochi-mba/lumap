---
id: parts-of-the-day-cross-over
title: One part of the day fades into the next instead of cutting
status: open
priority: 3
area: ambient
files: [crates/lumap-session/src/state/ambient.rs, crates/lumap-core/src/project/ambient_ops.rs, crates/lumap-core/src/ambient.rs]
depends: []
added: 2026-12-15
---

When a part of the day ends with nothing after it, the scene now fades to black (Look::light, Editor::ambient_drawn_hour). Between two parts that both have a piece the swap is still a cut, on the hour, in a dark room.

Wanted: the piece that goes and the piece that comes cross over the fade length. with_ambient_look can be given two hours and a share; the sounds already fade by themselves.

Done when: a test steps from Dusk to Evening and finds both pieces part way in, never more light than one of them at full, and the same for a rule that hides one piece.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-parts-of-the-day-cross-over.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
