---
id: editor-what-a-mapper-expects
title: Editor: typed positions, real align and distribute, drawn masks, blends in percent
status: open
priority: 3
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. What someone from MadMapper or Resolume misses: typed X/Y for the active handle, numeric move/scale/rotate, align and distribute, drawn or curved masks, a mask for a whole projector, blend black level, blend widths in percent or pixels (they are raw 0-0.5 fractions). Every frame clones all shapes per view. Split when taken; each is one change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
