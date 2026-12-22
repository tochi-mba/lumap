---
id: last-nights-note-is-noted-by-a-person
title: Last night's note is put away only by a person
status: open
priority: 3
area: remote
files: [crates/lumap-control/src/web/roles.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the second reader of phone-shows-last-night-note (written, read, not landed). In that change a phone with a Full or Show link can press Noted on last night's note. A program holding only the link's bare token can press it too. It changes nothing on the wall and the Go live check still finds a moved projector, but the owner may then never see the note. Decision D12: a program is not a person. Done looks like: Noted is accepted from the computer and from a remembered phone (one that joined by invitation or PIN), refused with its reason for a bare token, by the same 'who asked' test the other approvals use; one test through /api/param each way. Lands with or after phone-shows-last-night-note. No UI change for a person.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
