---
id: editor-arrows-move-what-you-clicked
title: Editor: arrow keys move the surface you just clicked; new and duplicated ones do not hide the old
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Arrow keys do nothing after clicking a surface until a handle is clicked or Tab is pressed (handles.rs 526, 643). '+ surface' makes a full-frame surface exactly over the last (objects.rs 184) and Duplicate lands exactly on the original (lumap-core project/mod.rs 569). There is no Ctrl+C / Ctrl+V for surfaces. Names are ids and Escape applies a rename; no rename or thumbnail in the tree; zoom and pan have no visible controls or clamp; undo labels are parameter addresses. Done: arrows nudge the selected surface (Shift 10x, Alt 0.1x); a new or duplicated surface is offset and selected; Ctrl+C/V/D work on surfaces; Escape cancels a rename; undo says what it undoes in words; zoom has + / - / fit.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
