---
id: docs-requirements-measured
title: Measure lumap on a real machine for one projector and for two with a camera, and put the numbers in docs/requirements.md
status: open
priority: 3
area: docs
files: []
depends: []
added: 2026-12-14
---

docs/requirements.md says nothing has been measured yet. On the rig, run a show on one projector, then two projectors with the camera open, and note the machine (CPU, GPU, RAM, Windows version) and the frame rate the status bar shows, with and without a heavy look and a 1080p video. Write the machine and the numbers in the 'How fast a computer it needs' section; state only what was measured.

## Docs & ADRs to update

- User documentation pages:
  - `docs/requirements.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
