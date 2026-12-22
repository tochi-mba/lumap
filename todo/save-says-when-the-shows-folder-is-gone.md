---
id: save-says-when-the-shows-folder-is-gone
title: Save does not make a missing show folder without saying so
status: open
priority: 2
area: session
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/safety_copy.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of opened-safety-copy-is-autosaved-somewhere, by reading, not run. An autosave no longer makes a show's missing folder again, but Save on the show's own path does (Project::save calls create_dir_all) where the system allows it. When a drive is mounted there later (a mount folder a person can write to), the saved file is hidden under it, and the safety copies were deleted because it was a save. On Windows a missing drive refuses the save and nothing is lost. The owner's word is wanted: refuse Save while the folder is gone and point at Save As, or save and keep the safety copies. Done looks like: a test renames the folder away, presses Save, and finds the work in a place that was named to the person. Read by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
