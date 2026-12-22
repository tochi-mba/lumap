---
id: autosave-failing-does-not-retry-every-frame
title: Autosave: a folder that cannot be written is tried again in a while, not every frame
status: open
priority: 1
area: session
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. A failed autosave is retried every frame on the draw thread because mark_saved only runs on success (session.rs 315, autosave.rs 335); a read-only folder or a full disk pins the status line and floods the log. Save does not retry a file held by OneDrive or antivirus (lumap-core project/mod.rs 466). Done: backoff (5 s doubling to 5 min), one notice with 'Save somewhere else', autosave falls back to the settings folder, a save retries a sharing violation three times; tests with a read-only folder. See files-written-off-the-draw-thread.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
