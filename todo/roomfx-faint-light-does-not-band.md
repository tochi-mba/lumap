---
id: roomfx-faint-light-does-not-band
title: Room effects: faint glows keep their colour levels
status: open
priority: 2
area: render
files: [crates/lumap-vision/src/paint/light.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Light is stored premultiplied in 8 bits and divided back out (paint/light.rs 51, 32), so every faint glow has few colour levels and bands on a wall. Done: the effects' working buffer is 16 bit or float with dither on the way to 8, a test draws a slow ramp under 5 % and counts its levels, and the frame time is measured before and after.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
