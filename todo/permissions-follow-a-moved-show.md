---
id: permissions-follow-a-moved-show
title: Permissions are kept by the show file's full path, so a moved or renamed show asks again
status: open
priority: 3
area: app
files: []
depends: []
added: 2026-12-22
---
Read from the code, not run: crates/lumap-session/src/consents.rs (show_key, resolved_key) keeps what a person agreed to under the show file's full path. Moving or renaming the file, or its folder, leaves the answers behind: the show asks everything again, and another show put at the old path takes the old answers. Wanted: a moved show is recognised or says plainly why it asks again, and a different show at an old path never gets answers given for another. Done: tests for a moved show and for another show at the same path. UI/UX: no new window; the existing question says why it asks again. High consequence: a reviewer who did not write it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
