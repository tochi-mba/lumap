---
id: camera-says-the-truth-about-recording
title: Camera pill: it does not say 'Nothing is recorded' while a scan keeps a photo
status: open
priority: 2
area: camera
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. 'Nothing is recorded.' (camera_pill.rs 17) is shown during a scan that writes camera.png of the room (scan/data.rs 695). One switch has three names and a scan error shows JSON (live.rs 25). Borrow a Colour contradicts itself in a show. Done: the pill says what is kept and where while a scan runs, with 'Do not keep photos'; one name for the switch; errors in words.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
