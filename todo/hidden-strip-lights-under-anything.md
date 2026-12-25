---
id: hidden-strip-lights-under-anything
title: Hidden Strip Lights glow properly under any edge
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/whole.rs]
depends: []
added: 2026-12-21
---
Under, Above and Sides throw spikes on edges that are not level; the glow is a thin rim; when the surface it follows is renamed or deleted, or the show is rendered without the app, it floods the whole wall with flat light. Formulas, colours and lines are in library-audit-light-2026-12-21.md in the session notes (audit of 2026-12-21: 1.5 out of 5).

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** Hidden Strip Lights is a Light tile in the Library: a soft glow that seems to come from a strip of lamps hidden under, above or beside one mapped surface (a shelf, a bed, a cupboard). Three faults:
1. On an edge that is not level (a slanted shelf, a round table) the modes Under, Above and Sides throw bright spikes instead of an even glow.
2. The glow is a thin rim. It should fall off softly over a hand's width or more, as real strip light does.
3. When the surface it follows is renamed or deleted, or the show is rendered without the app (`lumap render`), it floods the whole wall with flat light. It must never light more than its glow: with no surface to follow it draws nothing.

**Where it lives:** crates/lumap-session/src/room/whole.rs (the settings are kept under a string key in `Project::extra`, lines 249 to 255: the reach in projector pixels), `hidden_strip_controls` in crates/lumap-app/src/editor/panels/steps/roomview.rs, `Tile::HiddenStrip` in panels/steps/content.rs.

**Cannot be acted on as written:** the formulas, colours and line numbers are in library-audit-light-2026-12-21.md "in the session notes", which is not in this repository. The owner or the lead has to put that file under docs/plans/ (or paste the numbers here) before this is taken.

**On the wall:** a warm glow under a real shelf, brightest at the edge, gone within about 20 cm, the same along the whole edge whatever its slope. It does not move by itself. With music it may breathe slowly with the level, never faster than once a second. It starts with a one-second fade up and ends with one.

**UI/UX:**
- Where: Design workspace, Library tab, Light filter, the tile "Hidden Strip Lights", and its controls under the Light tiles.
- The surface it follows is chosen by name in a combo with a label. When that surface is deleted: the glow goes dark, and the controls say "The surface this light followed is gone" with **Pick another surface**. When it is renamed the glow follows the rename and nothing is said.
- Reach is a slider in words and a number ("How far the glow reaches: 20 cm" if the scan knows sizes, else a share of the surface), Under / Above / Sides are named choices, not icons alone.
- Changing any of it is one undo step. It is a source like others: Blackout covers it and nothing of the editor reaches the wall.
- `lumap render` of a show with a strip whose surface is missing prints one warning line naming the source and draws no light for it.

**Safety:** never full white; warm by default; no flashing.

**Frame time:** 8 ms at 960x540 with three strips; measure the median over 600 frames in a release build and give it in the pull request.

**Done looks like:** a test draws the strip under a level, a slanted and a round edge and finds no pixel brighter than its neighbours by more than a small step along the edge (no spikes); the glow's fall-off is smooth over the reach; deleting the surface (through the editor's real delete) leaves a black frame and the words above (UI test); a CLI test renders a show with a dangling strip and finds no lit pixel and the warning; docs/design/library.md; CHANGELOG.md, under fixes.

## Docs & ADRs to update

docs/design/library.md.
