---
id: rooms-notice-a-new-room-and-ask
title: Rooms: lumap notices it is somewhere new and asks once
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/moved.rs]
depends: [rooms-each-room-keeps-its-own]
added: 2026-12-22
---
Audit 2026-12-22. lumap never notices a new room: the moved-camera check throws away matches it is unsure of (editor/moved.rs 96), so a different room is silence. Also the camera is stored by device name, so another room's webcam reads as 'no camera', and an unsaved show's scan in <settings>/unsaved/ goes after 30 days (scan/home.rs 20) with no word. Wanted: when the displays differ from the room's, or the moved check stays unsure, one card: 'Is this still Bedroom?' with Yes, 'A new room' (asks its name) and a list of known rooms; never guess. The welcome page groups shows by room. Done: a UI test for each answer, and the 30-day removal is said before it happens.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
