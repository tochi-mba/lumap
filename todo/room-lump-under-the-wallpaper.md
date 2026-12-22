---
id: room-lump-under-the-wallpaper
title: Something under the wallpaper that runs about the whole wall and squeezes past the door frame
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fx/nature.rs, crates/lumap-vision/src/room_fx/topography.rs]
depends: [look-under-the-wallpaper]
added: 2026-12-22
---
The room-wide half of look-under-the-wallpaper, split off on 2026-12-22 when the one-surface look was written. Its ideas are the two folded in there ("Under the Wallpaper" and "Lump under the wallpaper").

What is wanted: a room effect under "Room FX". A hill lit from one side, with a few creases behind it and everything else black, runs about the scanned wall. It follows the seams of the room and cannot cross a depth step, so it goes round the door frame, and it stretches thin to pass a narrow gap. A shadow or a hand over it flattens it and it squirts out sideways, no faster than it could really go. A second one chases it on a loud bar. With no scan it has the whole wall; with no camera it freezes when it likes.

Hard part: light cannot darken the far side, so it can read as a glowing ball or a torch beam. Keep the lit crescent thin and the pool dim (about a quarter of full light) and ragged, and judge it on a photo of the wall before adding behaviour.

Safety: no place brightens more than three times a second at any speed, nothing is full white, it comes and goes with a fade.

Done: a test shows the path keeps off a depth step and out of holes in the masks; another that a shadow over it moves it aside; a render on the demo scan is looked at; a try-out card for the real wall.

## Docs & ADRs to update

- User documentation pages: the room effects page under `docs/design/`, `docs/terms.json`, `docs/ordinary-names.txt`, then `cargo xtask docs`.
- `CHANGELOG.md` and the What is new page of the version it ships in.
- A `tryout/` card for the real wall.
- Implementer note: add any extra doc pages, ADRs or screenshots found while building.
