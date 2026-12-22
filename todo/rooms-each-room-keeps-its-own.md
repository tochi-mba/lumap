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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- `crates/lumap-session/src/state/ambient_room.rs`: `RoomAmbient::capture`, `apply_to`, `default_path` (the one `ambient-room.toml` beside the settings), `save_to_path`, `load_from_path`, the `.last.toml` copy, and on the editor `preserve_room_ambient_from`, `take_room_ambient`, `use_room_file`, `keep_room_ambient`. The test that pins today's behaviour is `a_new_show_keeps_the_room_and_its_projector`.
- `crates/lumap-app/src/editor/mod.rs`: New and Open call into these. The person is told about a damaged room file by `room_health.rs` (named in the module comment).
- The promise in the guide: `docs/ambient/room-switch.md`, "Kept in the room".
- Line numbers above are the audit's and may have moved.

## Done looks like

- A show file names its room (`room = "<id>"`, an optional field with a default, so no schema bump unless the reviewer finds one is needed; if it is, add the migrate arm and a test with a literal old file).
- The room's scene lives in `<settings>/rooms/<id>/ambient-room.toml`. The old single file becomes the first room once, and is kept as a copy, not deleted.
- The test in the task (bedroom, New in a second room, edit, back to the bedroom show, bedroom scene and file byte-for-byte as before) drives `Editor` the way the File menu does, not the functions one by one.
- Opening a show never changes it unasked: after Open, the show is not marked unsaved and saving it writes the same bytes, unless the person answered a question.
- This writes and can lose a person's files: it needs a reviewer who did not write it (CONTRIBUTING.md), and that reviewer reads the tests.

## UI/UX

- This task adds no question (rooms-notice-a-new-room-and-ask does). Until that one lands a new show must still get a room without asking: New show stays in the room of the show that was open; *New show, keep the projectors* (the File menu's second entry, `panels/shell.rs`) likewise. Say in the change how a second room comes to exist before the asking card does (a show opened on other displays, or only by the next task), so nobody is left with one room for ever.
- Where a person sees it: the room's name in one place only, next to the show's name in the top bar or on the Ambient workspace's first card ("Room: Bedroom"). Rename by clicking it; Enter keeps, Esc leaves. An accessible name ("Room name").
- When a show from another room is opened and its room has a scene of its own, lumap uses that and says once, in the status line: "This show is in Living room. Its own ambient scene is back." When the show names no room (an old file), it joins the room that is open now and nothing is said.
- Never a silent merge: if the open show's pins, followers or surfaces would be added to another show, ask first: "Bring the Bedroom's ambient scene into this show?" *Bring it* / *Leave this show as it is* (default, and what Esc does). One undo step.
- Failure: the room's file cannot be read: keep the `.last.toml` behaviour, name the room in the message, and offer *Use the last good one*.
- Live show: no room question and no switch of scene during a show; it waits until the show stops. Blackout is not touched.
- Guide: `docs/ambient/room-switch.md` "Kept in the room" (it must say per room), `docs/get-started/files.md` (where the room files are). `docs/terms.json`: "room" if it is not there. CHANGELOG under Fixed, with what was lost before.

## Split when taken

1. The room id in the show, the per-room file, the one-time move of the old file, and the round-trip test (R1, R2).
2. Open never merges unasked and never leaves the show changed (R3), with the question above.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
