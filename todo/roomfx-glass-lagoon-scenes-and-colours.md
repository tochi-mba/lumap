---
id: roomfx-glass-lagoon-scenes-and-colours
title: Glass Lagoon: choose the scene, the colours, how many bubbles and how high the water
status: open
priority: 2
area: library
files: [crates/lumap-core/src/project/room_tuning.rs, crates/lumap-app/src/editor/panels/steps/room/tuning.rs, crates/lumap-core/src/project/camera.rs]
depends: [roomfx-glass-lagoon-core]
added: 2026-12-22
---
Asked for by the owner on 2026-12-22: "add a frutiger aero room fx and fonts and options for stuff in the library, it is something loads of people seem to like ... it should be amazing, really immersive". The research is summed up here; the full report and the map of the code were written in the lead session's scratchpad (aero/research.md, aero/codemap.md) and their findings are in the plan file of the first change, docs/plans/untested/roomfx-glass-lagoon-core.md.

The name on the tile is **Glass Lagoon**. "Frutiger" is a typeface's trade name and "Aero" was Microsoft's, so both appear only as style words in the description and the search words ("frutiger aero", "aero", "2000s", "glossy", "bubbles", "aqua"), never as the name. Everything is drawn by code: no photograph, no sound and no picture from Microsoft, Nintendo, Apple or anybody else, and nothing that costs money.

## What a person sees

Under the effect's settings, below the sliders every room effect has, four more controls, each with a name a screen reader can say and a line of plain words under it:
- **Scene**: *The tour* (sky, then bubbles, then water, round again: the default), *Lagoon* (water to a third, always), *Open sky* (no water: sky, ribbons, bubbles as soap bubbles, grass on the ledges), *Under water* (the line above the top of the wall: caustics, rays and bubble strings everywhere), *Night glass* (the dark variant: black, ribbons and a few large bubbles).
- **Colours**: five named sets, each shown as five small swatches: *Clear Day* (#EAF9FF #7FD6F7 #1FA9E6 #0A5FA8, accent #A6E22E), *Meadow Glass* (#F4FFE3 #B9E769 #5DBB3F #1F7A4D, accent #38C6D9), *Night Lagoon* (#7FE9FF #1FA8D8 #0B5C94 #04263F, accent #A8F04A: the default, because most walls are not white), *Reef Sunset* (#FFF0C9 #FFC46B #FF8A73 #1B7FA6, accent #21C7C1: its orange is kept away from saturated red), *Aurora Pool* (#C9FFE9 #4FE3B0 #19A7C9 #2B3F9E, accent #B98CFF). The effect's own colour setting tints whichever is chosen.
- **Bubbles**: few to many.
- **Water height**: from none to the top of the wall; in *The tour* it sets how high the tide comes.

Changing any of them eases over a couple of seconds on the wall, never a cut, and never a rise in light faster than the effect's own limit.

## How

New optional fields on `RoomTuning` (`crates/lumap-core/src/project/room_tuning.rs`) with serde defaults, so old shows open unchanged and no schema number moves; a parameter address each (`/source/<id>/scene`, `/palette`, `/bubbles`, `/water`) through the same `param` and `apply` the others use, so OSC, MIDI, cues, undo and the inspector work without more code; clamped in `sane`. The two choices are stored as their names, as `text` is. The controls go in `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`, shown only for this effect.

This changes what a show file holds, so it is built and tested, never only written: a round-trip test of a show with each field, a literal old show file that opens with the defaults, a cue that fades the water height, and a UI test of each control and its undo.

## Done looks like

A person picks *Under water* and *Reef Sunset*, saves, reopens and sees the same; a cue raises the water over ten seconds in a show; a fader on a controller sets the bubbles; undo puts each back.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
