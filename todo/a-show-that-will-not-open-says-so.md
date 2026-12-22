---
id: a-show-that-will-not-open-says-so
title: Start-up: a show that will not open says so in a window, never a silent exit
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. A show that fails to open at start (double-click, or lumap show --start-up) makes lumap exit silently: editor/mod.rs 159 'Editor::open(path)?' ends in main.rs 445 eprintln! in a windows_subsystem = windows binary (main.rs 8), so nothing is seen. Open errors elsewhere are parser text with no next step (editor/mod.rs 737). Done: the app opens on the welcome page with a card: which file, why in plain words, and Open the autosave / Open an earlier version / Choose another; a test starts with a broken file.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
