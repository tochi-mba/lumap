---
id: aiming-on-the-phone-page-and-in-the-palette
title: Follow Aim it on the phone page, and start it from the command palette
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_aim.rs, crates/lumap-app/src/editor/panels/command_palette.rs]
depends: []
added: 2026-12-22
---
What is left of aim-a-camera-by-the-wall. Aim it itself is in the app: the button and its marks over
the camera's picture (crates/lumap-app/src/editor/panels/steps/camera_aim.rs), the run
(crates/lumap-session/src/sighting_aim.rs) and the judging (crates/lumap-vision/src/sighting/aim.rs).
Read from the code on 2026-12-22:

1. lumap's phone page shows nothing of it. Wanted: while aiming runs, the same dots, arrow and words
   as AimStatus::primary (it already serialises) on the phone remote page, sent on the one event
   stream, for the roles that may see the room's camera. The phone that is itself the camera is
   phone-page-is-a-camera, which draws the same marks over its own picture: build the drawing once.
2. The command palette (Ctrl+K) has no "Aim the camera". It should open Rig, show the Camera card and
   do what the Aim it button does, with the same reasons when it cannot.
3. start_aim_from_card takes a projector that has a display chosen as being on it, also when that
   display is not plugged in; the check beside it (projectors_to_ask in
   crates/lumap-app/src/editor/sees.rs) leaves those out with unplaced_projectors. Do the same here and
   say "This projector is not on a display yet."

Not here: aiming goes on only while the Camera card is drawn, so leaving Rig freezes the squares on
the wall. That is item 5 of scan-buttons-that-do-what-they-say.

Done: a test drives the event stream while aiming runs and the page's own test draws the marks from
it; a UI test starts aiming from the palette; a UI test has a projector whose display is gone.
UI/UX: marks and words are the same everywhere; a screen reader on the phone hears each change once.
Docs: docs/rig/camera-check.md, docs/interactive/phone-remote.md, CHANGELOG.md.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
