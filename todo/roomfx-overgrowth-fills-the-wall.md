---
id: roomfx-overgrowth-fills-the-wall
title: Overgrowth: the vine fills the wall and withers, instead of eating its own tail
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/vines.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Best rated (4.0) with a likely bug: add() overwrites the oldest segment once the 2200-segment ring is full (vines.rs 278-286), at full glow, so by the audit's estimate the ring turns over in 4-5 s, the 45 s wither never plays and the wall never fills. Confirm on film first. Done: growth slows as the ring fills, the oldest wither before they are reused, and a test runs two minutes and finds segments at every age.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
