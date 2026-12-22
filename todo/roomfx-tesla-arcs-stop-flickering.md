---
id: roomfx-tesla-arcs-stop-flickering
title: Tesla arcs: strikes are eased events under three a second, soft and bloomed
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/arcs.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Worst rated (1.5). 7 bolts a second times intensity, up to 31 with sound and a trigger (arcs.rs 225), each flat white (252), not anti-aliased (189): flicker well over 3 Hz by design, which is also a photosensitivity fault. The 'raised hand' is the first noisy mask pixel (103). Done: a strike is an eased event with re-strikes, never more than 3 flashes a second whatever the drive; segments anti-aliased with bloom and a capped white; light_edges_near at each strike so the room's real edges flash; the hand is the smoothed mask's top; a test counts flashes a second at full drive.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
