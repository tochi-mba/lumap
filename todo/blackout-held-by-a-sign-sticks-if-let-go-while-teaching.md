---
id: blackout-held-by-a-sign-sticks-if-let-go-while-teaching
title: Blackout held by a hand sign lets go even if teaching starts meanwhile
status: open
priority: 1
area: vision
files: [crates/lumap-core/src/camlearn.rs]
depends: []
added: 2026-12-22
---
Found reading things-that-answer-people: when a hand sign holds Blackout and the person lets the sign go while a teaching session is running, the release may never be seen and Blackout stays on until someone presses it off. Blackout staying on is the safe side, but the wall going dark with no way shown to bring it back is a show stopper. Done when a test holds Blackout by a sign, starts teaching, drops the sign, and Blackout is released (or the app says plainly how to release it). Safety work: build and test it before it lands, with a second reader.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, crew4-blackout-held-by-a-sign): Written 2026-12-22, not built or run: see docs/plans/untested/blackout-held-by-a-sign-sticks-if-let-go-while-teaching.md
