---
id: scan-warns-on-virtual-camera-exposure-swing-and-glare
title: Scan warns plainly on virtual-camera exposure swings, room light, and collapsed decodes
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/trouble.rs, crates/lumap-vision/src/exposure_solve.rs, crates/lumap-session/src/scan/checks.rs, crates/lumap-session/src/scan/data.rs]
depends: []
added: 2026-12-26
---
Real scans taken with a phone virtual camera showed 2x to 4x gain jumps between adjacent Gray-code stripe pairs (0.33 to 1.35, 0.26 to 0.81), high ambient room floor (black.png mean 31 to 35), and collapsed 3.6% valid pixel decode with failed lens fit that still silently produced broken squiggle photos and bogus faces. Detect severe inter-frame gain swings (max/min > 2.2 or adjacent pair > 1.8), high ambient black floor (mean > 20), and collapsed valid coverage (< 8% or missing lens fit), emitting plain-English Trouble guidance on locking exposure, dimming room lights, and shielding bounce. Done when unit tests cover exposure-swing, ambient-light, and collapsed-decode troubles and zero bogus faces are offered on collapsed scans.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
