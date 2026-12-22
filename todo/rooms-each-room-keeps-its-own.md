---
id: rooms-each-room-keeps-its-own
title: Rooms: name the room on screen, and ask before a scene goes into a show
status: open
priority: 1
area: ambient
files: [crates/lumap-session/src/state/rooms.rs, crates/lumap-session/src/state/ambient_room.rs, crates/lumap-app/src/editor/panels/room_ask.rs, docs/ambient/room-switch.md]
depends: []
added: 2026-12-22
---
The first part is written (2026-12-22) but **not built, not run and not reviewed**: see `docs/plans/untested/rooms-each-room-keeps-its-own.md`, and prove that first. It is meant to close the audit's R1 and R2 and half of R3. What is left after it is below.

## What is there now

- `crates/lumap-session/src/state/rooms.rs`: `Room {id, name}`, the list `<settings>/rooms/rooms.toml`, the scene of each in `<settings>/rooms/<id>/ambient-room.toml` (with its `.last.toml`, `ambient-override.toml` and `kept-casts` beside it). `Editor::use_rooms` (the app's start), `join_rooms_of` (in `adopt_services`, so every New and Open), `make_room` and `enter_new_room`, `room_name_problem`, `room`, `known_rooms`.
- A show names its room: `room = "<id>"`, optional, no schema bump. It is written when the show is saved, or by *This is a new room*. An id that is not one lumap could have made (`../x`) is no room. An id is the name's slug and six random letters and digits (`my-room-7f3k2a`), its own on every computer. A show naming an id this computer does not know has no room chosen, writes no room's file, and is given one by **Menu > Put this show in ...** (`put_show_in`).
- The old single `ambient-room.toml` became the room *My room* by a one-time copy; the old file is renamed `ambient-room.before-rooms.toml`, never deleted. A move that fails leaves the old file in use and is tried again.
- The scene carries only between shows of the same room (`preserve_room_ambient_from`). A show of another room gets that room's file and the status line *This show is in Living room. Its own ambient scene is back.*
- A show that has a file and takes the room's scene in is marked unsaved and says *My room's ambient scene was added to this show, which now has unsaved changes.* (`take_room_ambient`). A show with no file yet is not marked.
- A second room comes to exist by **Menu > This is a new room...** (`panels/room_ask.rs`, `Pending::NewRoom`): a name, then an empty show in the new room. The Menu shows *Room: <name>*. Greyed out during a live show.
- Tests: `crates/lumap-session/src/state/rooms_tests.rs` (bedroom, new room, edit, back: the bedroom's file byte for byte), `crates/lumap-app/src/editor/ui_tests/rooms_tests.rs` (the Menu's way in).

## What is left

1. **Ask before the scene goes into a show (the rest of R3).** Today a show of the same room with no scene of its own still takes the room's scene in by itself; it is marked and said, not asked. Wanted: "Bring the Bedroom's ambient scene into this show?" *Bring it* / *Leave this show as it is* (default, and what Esc does), one undo step. Then: after Open the show is not marked unsaved and saving it writes the same bytes unless the person answered. Also today: saving a show from before rooms adds its `room = "..."` line, which is a change of bytes the person did not ask for by name. (A show from before rooms, opened when several rooms are known, writes no room's file until it is saved: `RoomsHere::waits`.)
2. **The room's name on screen and renaming it.** Today the name is only in the Menu. Wanted: next to the show's name in the top bar or on the Ambient workspace's first card ("Room: Bedroom"); click to rename, Enter keeps, Esc leaves, accessible name "Room name". There is no rename at all yet: add `Editor::rename_room` beside `make_room` (the id and the folder stay).
3. **A damaged room file names its room.** `read_room_file` says "The room's saved scene was damaged": name the room, and offer *Use the last good one*.
4. **Ways to another show that do not read the room's file.** A playlist entry, the demo, *Start from a spot*, First light and the lab's `new` with `keep: "outputs"` go through `adopt_services` only: the show is in the right room and writes the right file, but its room's scene is not read (no merge, no "This show is in ..." line). Decide for each whether it should be.
5. **Kept casts of the first room** made before rooms stay in `<settings>/kept-casts` (their sources name them by full path, so they play); new ones go to `rooms/<id>/kept-casts`. Nothing removes a room or its folder yet.
6. `docs/terms.json`: "room" as a place lumap is used in (the phone link's *Room* role and *Room Mode* are other things).
7. This writes a person's files: it still needs a reviewer who did not write it (CONTRIBUTING.md), who reads the tests named above.

The asking card ("Is this still Bedroom?", the known rooms as a list, the start page grouped by room) is rooms-notice-a-new-room-and-ask.

## UI/UX (for what is left)

- Never a silent merge: the question in 1, in the editor window only, never on a projector; not during a live show (it waits until the show stops). Blackout is not touched.
- The room's name in one place besides the Menu; rename by clicking it.
- Guide: `docs/ambient/room-switch.md`, "One scene for each room" (written for the first part; change it when the question lands), `docs/get-started/files.md`. CHANGELOG.

## Docs & ADRs to update

- User documentation pages: `docs/ambient/room-switch.md`, `docs/get-started/files.md`.
- UI copy, glossary & validation: `docs/terms.json` ("room"), and rebuild `site/` (`cargo xtask docs`).
- Architecture Decision Record (ADR / Plans): none expected.

Note (2026-12-22, worktree-agent-a5b06cb20e87a7155): Decided by the lead, to do later: keep dated copies of a room's scene in place of the single ambient-room.last.toml, which the next start or opening writes over, so a scene replaced by another show's is still there days later.

Note (2026-12-22, worktree-agent-a5b06cb20e87a7155): Decided by the lead, to do later: at start, tell the person when ambient-room.before-rooms.toml exists and no room has a scene (a power cut can leave it so), and where that file is.
