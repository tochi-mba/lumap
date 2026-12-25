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

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

`crates/lumap-session/src/scan/checks.rs`, `extra_cams.rs` (tests `extra_cams_tests.rs`, `session_multicam_tests.rs`), `multicam.rs`; `crates/lumap-app/src/editor/lent_cameras.rs`; camera roles in `crates/lumap-core/src/project/camera_slot.rs` ("Second view"); the cameras' cards in `crates/lumap-app/src/editor/panels/steps/camera_slots.rs`; UI tests `ui_tests/multicam_setup_tests.rs`, `multicam_map_tests.rs`. Guide: `docs/rig/several-cameras.md`.

## UI/UX

- No new button: scanning all projectors picks, for each, the camera that sees most of it. The person is told, never asked: in the scan's progress "Scanning Right through Second view (it sees all of it; Main sees none)." and on the results "Right: scanned through Second view."
- When no camera sees a projector: "No camera sees Right's light. Turn one towards it, then scan Right." with *Scan Right*. The others are still scanned.
- When two cameras each see part: use the one that sees more and say what share ("Second view sees 80 %"); joining two partial views is not this task.
- An expert can choose: the projector's scan menu gets *Scan through...* with the cameras by name. Accessible names; the choice is said back in the same line.
- One camera stream only is opened at a time for scanning, as the hub allows; nothing changes during a live show (no scan can start then).
- Guide: `docs/rig/several-cameras.md`: correct "Every camera is equal to the main one" and the "nothing uses them yet" line so the page says what is true. CHANGELOG under Fixed.

## Done looks like

The session test in the task (two fake cameras, each seeing one of two projectors, both scanned, each through the right camera), plus a UI test that reads the "scanned through" line, plus the no-camera-sees-it message.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
