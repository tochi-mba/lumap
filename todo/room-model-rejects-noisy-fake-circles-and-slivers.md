---
id: room-model-rejects-noisy-fake-circles-and-slivers
title: Room model rejects noisy fake circles and unusable slivers
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_model/build.rs, crates/lumap-vision/src/room_model/round.rs, crates/lumap-vision/src/room_model/build_tests.rs]
depends: []
added: 2026-12-26
---
Real room scans hallucinated a 602x602 Round lamp circle over hallway glare squiggles (flat=0.07, fit=0.09) because add_facet_faces did not check flatness or plane fit before emitting a circle and clamped flatness up to sure=0.50; other scans emitted narrow 50px curtain slivers and edges with zero measured support. Gate circle emission on facet flatness >= 0.6 and solid plane fit (flat >= 0.30, share_fitting >= 0.45), compute sure honestly without clamping low flatness to 0.50, and filter narrow/unseen facet slivers. Done when unit tests prove low-flatness glare blobs never emit Round lamp and thin/unseen slivers are dropped while legitimate small lamps and frames survive.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
