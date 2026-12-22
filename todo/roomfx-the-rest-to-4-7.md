---
id: roomfx-the-rest-to-4-7
title: Room effects: Letters, Shadow fill, Shadow monsters, Marble run, Bounce, Trace up to 4.7
status: open
priority: 2
area: looks
files: []
depends: [roomfx-every-effect-gets-the-kit, roomfx-first-seven-hear-the-room]
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. After the kit and the drive are in, the audit's order of need is Tesla arcs, Letters, Shadow fill, Shadow monsters, Marble run, Bounce, Trace, Relief contours, Kintsugi, Snow, Cascade and pool, Wave tank, Shadow portals, Fireflies, Overgrowth (the middle of that order is an estimate from code). Split this into one task per effect when taken: film it, rate it, change the three things that buy most, film again; done for an effect is 4.7 or better from a rater who did not write the change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
