---
id: app-share-and-install
title: Wall apps and games: one file to send to a friend, and a safe way to open it
status: open
priority: 3
area: library
files: []
depends: [app-make-your-own-in-a-sentence]
added: 2026-12-22
---
Owner 2026-12-22. A made app or game is kept with the show only; there is no way to hand one to a friend. Wanted: 'Send this app' writes one .lumapapp file (the sentence or the manifest, its pictures and sounds, no code that runs unasked); opening one shows what it is, who it says made it, what it needs, and asks before it is added to the Library; a kit app that runs a program is never started without a yes each first time. Done: round trip test, a file that names a path outside itself is refused, the guide says how. See security area before taking it.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
