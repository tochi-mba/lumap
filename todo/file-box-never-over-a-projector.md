---
id: file-box-never-over-a-projector
title: A file box always opens on the editor's screen
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/chooser.rs]
depends: []
added: 2026-12-22
---
On Windows and Linux a file box is opened on a thread of its own with no parent window (open_here in dialogs_io.rs), so the system places it and it can land over a projector's window while the show is being built. On macOS it belongs to the editor's window since 2026-12-22. Decide how: a parent window given from another thread ties the two windows' input together on Windows and may hold the frame. Done when a box opened with a projector window open always comes up on the editor's screen on Windows, and the picture keeps moving while it is open (tried on the rig).

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
