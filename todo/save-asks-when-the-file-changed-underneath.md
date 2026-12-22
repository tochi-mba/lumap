---
id: save-asks-when-the-file-changed-underneath
title: Save says so when the show's file was changed on the disk since it was opened
status: open
priority: 1
area: session
files: [crates/lumap-session/src/state/versions.rs, crates/lumap-session/src/state/session.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of opened-safety-copy-is-autosaved-somewhere, by reading, not run. Save compares nothing with the file as it was opened: write_show (state/versions.rs) keeps what the file holds as an earlier version and writes over it. So a show edited on another computer while this one had a safety copy open (or simply had the show open) is replaced without a word; its work is only in Earlier versions, and only when that copy could be made: a copy that cannot be made is said and stops nothing. Done looks like: the editor remembers what the file held when it was opened or last saved by it (its own live writes count as its own), and a Save that finds something else asks once: 'This show was changed somewhere else since you opened it. Save over it, or save as a copy?' Never a dialog over a live show: there it saves as a copy and says so. Test: open, change the file on the disk, press Save, read both files back. The saving kind: read by someone who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
