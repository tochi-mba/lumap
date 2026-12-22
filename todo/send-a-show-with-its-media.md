---
id: send-a-show-with-its-media
title: Files: a show can be packed with its media and opened on another computer
status: open
priority: 2
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Media outside the show's folder is stored as an absolute path (scan/home.rs 97) and there is no pack-to-send command; relinking is one file at a time; recents that are missing vanish; a show file dropped on the window is refused; there is no settings reset. For git users: .autosave, .history and .tmp-* side files are undocumented, saving drops comments and migrates silently, permissions are keyed by full path. Done: File > Pack to send writes a folder or zip with relative paths; relink by folder; a dropped show opens; missing recents are shown greyed with Find; a docs page with a .gitignore; `lumap pack` in the CLI.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
