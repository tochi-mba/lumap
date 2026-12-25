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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

- The moved-camera check: `crates/lumap-app/src/editor/moved.rs` (its messages: "Projector shifted: ... Scan again.", "Cameras bumped: ...", "Daylight changed: ..."; tests in `moved_tests.rs`).
- Unsaved shows' scans and the 30 days: `crates/lumap-session/src/scan/home.rs`, `KEPT_DAYS`.
- The welcome page's list: `crates/lumap-app/src/editor/panels/start.rs`, the section *Recent shows*; tests in `ui_tests/start_page_tests.rs` and `panels/start/tests.rs`.
- Displays as lumap knows them: `crates/lumap-session/src/displays.rs`, `crates/lumap-app/src/editor/displays.rs`, and the asking card for a new display `display_ask.rs`.
- A room's identity comes from rooms-each-room-keeps-its-own.

## UI/UX

- When: at start or when a show opens, if the displays are not the room's, or the moved check stays unsure for a few seconds. Once per start. Never during a live show, a scan or a recording: it waits. It is a card in the editor window only, never on a projector.
- The card, in the editor's notice place (the same place the new-display question uses, `display_ask.rs`): title "Is this still Bedroom?" and one line why: "The screens plugged in are not the ones lumap knows for Bedroom." or "The camera sees a different wall."
- Buttons, each with a unique accessible name: *Yes, this is Bedroom* (default, Enter); *A new room* (opens one text field "What do you call this room?", with *Use this name*; an empty name is not accepted and says "Give the room a name, for example Living room"; a name that exists says "There is already a room called that. Use it?"); *Another room I have used* (a list of known rooms by name, arrow keys and Enter). Esc is "ask me later" and changes nothing.
- lumap never guesses. With no answer it goes on with the show as opened and shows a small line "Room not confirmed" with *Answer now*.
- After *A new room*: say what happens next in one line: "Living room starts empty. Bedroom keeps its scene." and offer *Scan this projector*.
- A wrong answer can be taken back: Undo, and the room's name next to the show's name opens the same three choices.
- The camera of another room: where today's message is "no camera", say "The camera this show used (name) is not here. Choose the one in this room." with the camera list.
- The 30 days: before an unsaved show's scan is removed, say so at the start page at least 7 days ahead: "The scan of an unsaved show from 12 December will be removed on 11 January. Save the show to keep it." with *Open it*. Nothing is removed without that line having been shown once.
- Welcome page: *Recent shows* grouped under each room's name, the room that is here first; shows with no room under "No room yet". Group headings are text, not colour.
- Phone remote: nothing. Guide: `docs/ambient/room-switch.md` and `docs/get-started/files.md`; `docs/terms.json` for "room". CHANGELOG under Added.

## Done looks like

- A UI test (egui_kittest) for each answer: Yes, a new room with a name, a known room, and Esc; one that the card does not appear during a show; one that the start page groups by room; one for the removal warning with a clock set forward.
- A session test with fake displays that differ from the room's raises the question once, not every frame.

## Split when taken

1. The card and its three answers. 2. The start page grouped by room. 3. The warning before the 30-day removal, and the camera-by-name message.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
