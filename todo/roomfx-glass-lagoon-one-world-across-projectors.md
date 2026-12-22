---
id: roomfx-glass-lagoon-one-world-across-projectors
title: Glass Lagoon: one water line and one world across every projector in the room
status: later
priority: 3
area: library
files: [crates/lumap-session/src/room_view.rs, crates/lumap-session/src/room/nature.rs]
depends: [roomfx-glass-lagoon-core]
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

Today every projector's room effect runs by itself with the same seed, so two walls show the same pattern side by side, a bubble that leaves one projector's light does not arrive in the next, and the water line is level only in each projector's own picture (it bends at a corner the projector does not face squarely, and it follows a tilted projector).

What it should be: one simulation for the room, in the camera's picture (`room_view` already lays one picture over everything the camera sees and warps each projector's share through its scan), so a bubble crosses from wall to wall, the water line is one line, and the sun is in one place. A true level needs depth (two camera positions) or a tilt setting a person can nudge until the line looks right.

This is the strongest single proof that the room, and not a picture, is full of water. It is later because it needs a shared simulation between sources that today run on separate threads, and it should be designed once for every room effect, not for this one alone.

Done looks like: with two projectors on two walls, a film from the camera shows a bubble leave one and arrive in the other at the right height, and the water line meeting at the corner.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
