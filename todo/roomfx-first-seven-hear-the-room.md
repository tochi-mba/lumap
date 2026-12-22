---
id: roomfx-first-seven-hear-the-room
title: Room effects: the first seven react to intensity, the beat, lamps and clutter
status: open
priority: 2
area: looks
files: [crates/lumap-session/src/room.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Trace, Letters, Shadow fill, Shadow monsters, Snow, Bounce and Marble run get only colour, speed and text (lumap-session/src/room.rs 452); they cannot react to intensity, beat, lamps or clutter, and a negative speed is not clamped for them (room.rs 464). Done: all seven take the same drive as the later eight, speed is clamped, and a test moves each drive value and sees the picture change.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
