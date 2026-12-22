---
id: pass-it-on-knows-phone-seats
title: Pass it on knows who holds a phone seat
status: open
priority: 2
area: game
files: [crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-22
---
Found when the lamp game Pass it on was read (branch not landed yet): its who_holds reads controllers only, so a player on a phone seat is never the holder. Wanted: a phone seat can hold and pass. Done: a test with one controller and one phone seat passes the lamp both ways.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
