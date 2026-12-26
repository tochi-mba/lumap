---
id: surfaces-rectify-every-quad-to-its-level-plane
title: Every scanned surface rectifies to a level upright rectangle on its physical plane
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/outline_surface/shape.rs, crates/lumap-session/src/scan/map_room.rs, crates/lumap-session/src/outline_surface/drawn_room.rs, crates/lumap-session/src/outline_surface/shape_tests.rs]
depends: []
added: 2026-12-26
---
When a projector sits slanted (yaw, pitch, or roll), map_room currently skips make_true on plain 4-corner quad surfaces (map_room.rs:446 and shape.rs:93), Ruler::of hardcodes None instead of the scan's learned focal length (shape.rs:154), and order_quad can align to projector orientation rather than physical room level/up. Update make_true and map_room so every scanned quad surface is rectified to a true level, upright, true-aspect metric rectangle on its physical plane (using a Mask::window when the physical outline is clipped by a slanted projector frustum), pass the learned lens focal length into Ruler::of, preserve room up/level orientation regardless of projector roll, and use lit_outline when punching child cutouts. Done when an end-to-end slanted-projector test (35 deg yaw, 18 deg pitch, 12 deg roll) proves text and grid UVs projected onto a mapped wall quad land upright (< 1 deg tilt) and square (< 3% aspect error) on the physical 3D wall.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
