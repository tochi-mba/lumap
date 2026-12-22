---
id: roomfx-pops-and-whites
title: Room effects: no pops, no pure white: Kintsugi, Snow, Letters, portals, monsters
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/kintsugi.rs, crates/lumap-vision/src/room_fx/portals.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Kintsugi: a beat restarts the wave with a pop and runs a Dijkstra on the render thread (kintsugi.rs 207); at rest the seams are dull red-orange, not gold (RESTING = 0.22). Snow stops and restarts at its 4000 cap (snow.rs 66). Letters drops its oldest resting letters all at once (letters.rs 273). Every portal ember is born pure white (portals.rs 296). Monster blinks are one-frame switches with pure white eyes (shadowplay.rs 529). Done: each is eased or recycled one at a time, whites are capped and tinted, the Dijkstra is off the render thread or cached, seams rest gold.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
