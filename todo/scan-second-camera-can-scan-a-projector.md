---
id: scan-second-camera-can-scan-a-projector
title: Scan: a projector only the second camera sees is scanned through it
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/scan/checks.rs, crates/lumap-session/src/scan/extra_cams.rs, docs/rig/several-cameras.md]
depends: []
added: 2026-12-22
---
Audit 2026-12-22. A projector the Main camera cannot see is skipped even when a Second view camera photographed all of it (scan/checks.rs 160, extra_cams.rs 11, lent_cameras.rs 106), so cameras looking at different parts of the room need Main swapped by hand per projector. docs/rig/several-cameras.md 22 says 'Every camera is equal to the main one', false for scans, and line 129 'nothing uses them yet' contradicts line 57 and camera_looks.rs 101. Hands, shadows and zones reading only the show's camera is todo/one-room-many-eyes.md. Done: each projector is scanned through the camera that sees most of it, the scan says which, a test has two cameras each seeing one of two projectors, and the page says what is true.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
