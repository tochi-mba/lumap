---
id: editor-lock-means-locked
title: Editor: a locked surface cannot be changed, and does not catch clicks
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Lock holds only on the canvas: Fill the whole picture, Align, the Precise fields and Delete all change a locked surface (map_actions.rs 185, objects.rs 635), and a locked surface still catches clicks and blocks dragging what is under it (drag.rs 318-319). Done: every edit of a locked surface is refused in one place in the session with one status line, clicks pass through it, and a test tries each way in.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
