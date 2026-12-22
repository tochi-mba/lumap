---
id: rooms-each-room-keeps-its-own
title: Rooms: the bedroom and the living room each keep their own ambient scene
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/mod.rs, docs/ambient/room-switch.md]
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (rooms and several projectors and cameras). The structured-light scan is safe: it lives beside the show (<show>.scan/<output-id>/, scan/mod.rs 66) and a re-scan goes to a new .take- folder. What is not safe is the one per-computer ambient-room.toml (ambient_room.rs 318), keyed by nothing: scene, followers, night mode, pins, atmospheres and the surfaces, sources and whole outputs they use. R1: File > New in the living room starts with the bedroom's projector, blends, surfaces and scene (editor/mod.rs 699, ambient_room.rs 287, 308; the test a_new_show_keeps_the_room_and_its_projector at 653 pins it). R2, real loss: the first ambient edit in room two overwrites the file (490), and the .last.toml copy is rewritten at the next start, so someone who trusted 'the room keeps it' (docs/ambient/room-switch.md 116) and never saved a show loses the bedroom scene. R3: opening the other room's show merges the last show's pins, followers and surfaces into it without marking it unsaved (mod.rs 726, ambient_room.rs 429, 462); the next save bakes living-room surfaces into the bedroom file. Wanted: a Room {id, name}; room = "<id>" in the show file; <settings>/rooms/<id>/ambient-room.toml; the scene carries only between shows of the same room; the old single file becomes the first room. Done: a test goes bedroom, New in a second room, edit, back to the bedroom show, and the bedroom scene and file are byte-for-byte what they were; opening a show never changes it unasked.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
