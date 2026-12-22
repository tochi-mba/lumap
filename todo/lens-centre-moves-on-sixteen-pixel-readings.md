---
id: lens-centre-moves-on-sixteen-pixel-readings
title: Readings 16 px wide still move the lens centre wrongly
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/correspondence.rs]
depends: [lens-centre-moves-on-band-noise]
added: 2026-12-22
---
Found while lens-centre-moves-on-band-noise was written, in a throwaway copy of the fit: with readings 16 px wide the centre is still moved wrongly by a wide margin, before and after that change. The likely cause is the cleaning of correspondences dropping full stripes. Wanted: find the cause in Rust with a drawn room that fails first, then mend it. Done: that room keeps its centre and a really shifted centre is still found.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
