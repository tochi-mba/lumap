---
id: notifications-page-has-a-paragraph-twice
title: Docs: the notifications page says the banner paragraph twice, cut in the middle
status: open
priority: 3
area: docs
files: [docs/ambient/notifications.md]
depends: []
added: 2026-12-22
---
Read from the page, 2026-12-22. In docs/ambient/notifications.md, under 'The banner', the paragraph that starts 'Notifications banner.' holds two versions of itself run together: 'A very long notification is cut' is followed at once by 'the show opened are shown, each with what you picked for its app', and 'Windows only for now' and 'taking it out keeps them off the wall' stand twice. It looks like a merge that kept both sides. The older half also says the words go 'to the wall and nowhere else'; the newer half says they also go to your rules and, when asked, to your own phone. Done: one paragraph that says each thing once, checked against the code (what is shown, where the words go, what starts the reader again), then cargo xtask docs.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
