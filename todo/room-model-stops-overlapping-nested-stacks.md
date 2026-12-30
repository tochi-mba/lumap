---
id: room-model-stops-overlapping-nested-stacks
title: Room model stops overlapping nested surface stacks
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_model/build.rs, crates/lumap-vision/src/room_model/touching.rs, crates/lumap-vision/src/room_model/build_tests.rs]
depends: []
added: 2026-12-26
---
Real room scans showed stacked 64% to 100% overlapping panels (13 overlap pairs on curtain folds and 7 overlap pairs on wall/TV panels) because build_hierarchy treated any face 5% smaller with 78% overlap as a child and only checked beside() against same-parent siblings. Fix build_hierarchy to reject near-duplicate faces overlapping an existing face by 55% or more when area is over 55% of the larger face or on a compatible plane, cap nesting depth, require real edge support on children, and check beside() against all non-ancestor kept faces. Done when tests reproducing stacked curtain strips and overlapping wall/TV panels produce zero sibling/unrelated overlaps and zero Russian-doll stacks while keeping genuine inset doors and frames nested.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
