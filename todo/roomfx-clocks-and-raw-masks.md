---
id: roomfx-clocks-and-raw-masks
title: Room effects: clocks that do not run out, and people read from a steadied mask
status: open
priority: 2
area: looks
files: [crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-vision/src/room_fx/fireflies.rs, crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-vision/src/room_fx/portals.rs, crates/lumap-vision/src/room_fx/topography.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (room effects, from the code; the owner's rule is every effect at 4.7 of 5 or better, and none is: 1.5 for Tesla arcs to 4.0 for Overgrowth). Full plan per effect with quoted lines was in the audit; the lines below are what it rests on. Judge the result on film from crates/lumap-session/examples/room_fx_sheets.rs --film 20, not from the code. Clocks: f32 time in Vines, Fireflies and Ripples runs double speed from about 6 days and stops from about 12 (Ripples' lamp hum from about 3); Portals casts its clock to f32 (portals.rs 248) - a week-long room hits this. Relief contours' bright index lines jump to their neighbours every 12.5 s when the drift wraps (topography.rs 122, 201). Firefly wander is x-only and frame-rate dependent (fireflies.rs 472). Raw camera mask: Shadow portals' outline round people flickers (portals.rs 193), a still person fizzes in Wave tank (ripples.rs 243). Done: time is f64 or wrapped on a period, the contour wrap is seamless, wander is per second in both axes, the three effects read one temporally smoothed mask, and a test runs each at a clock of 30 days.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
