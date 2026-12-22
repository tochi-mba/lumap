---
id: a-kept-sighting-belongs-to-its-display
title: A kept camera sighting is tied to the display it saw
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/eyes/trust.rs]
depends: []
added: 2026-12-22
---
Found by the second reading of camera-a-renamed-display-keeps-what-it-saw: after that change a different projector of the same size at the same desktop place keeps the old answer. Harmless for what a sighting gates today, but eyes/trust.rs turns a kept answer into wall trust and its doc names beam masks. Before anything about light on people reads that trust, tie the answer to the display's own identity (an optional field beside the sighting) and drop it when another display stands there. Done: a test where another display of the same size takes the place and the answer is not kept for light.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
