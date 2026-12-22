---
id: editor-curves-keep-their-shape
title: Editor: Apply patches keeps the curve, and only the handles in use are shown
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Apply patches' says it keeps the shape but flattens it on every press (surface_shape.rs 374); the grid steppers do not load the selected curve's size; every tangent handle is always drawn, up to 2401. 'Corners locked by Room View ... scan mesh ... Convert to Quad' (surface_shape.rs 87-95) is jargon. Done: re-gridding resamples the existing surface (a test compares before and after within a pixel), the steppers show the current size, tangents show for the selected point only, and the locked card says it in plain words.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
