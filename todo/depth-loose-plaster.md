---
id: depth-loose-plaster
title: New 3D piece: Loose Plaster, a piece of wall falls off and shows what is behind
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/illusion.rs, crates/lumap-core/src/illusion.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---

Pitch: A piece of your wall the size of a plate cracks, breaks off and falls, and behind it are
old wooden slats, a pipe and a warm light.

The moment: The crumbs land on your real shelf and stay there. A good while later they fly back
up, one by one, and the wall mends itself.

How it works: Cracks run first, along the room's real seams where there are any. The piece drops
with its own weight, tumbling, and breaks on the ledge below. The hole is shallow: a ragged edge
showing 4 cm of broken thickness, bright on the side that catches the lamp and black on the other,
then slats with gaps, and light from deeper in. Something crosses behind the slats now and then: a
beetle, a string of bubbles in the pipe, or whichever creature is on a hidden leg of its trip just
there, which is the best use of it. The bass loosens crumbs and a big hit breaks off a new corner.
It opens in the evening and mends by morning. With no ledge the crumbs fade as they fall. With no
scan it opens in the middle of the surface.

Settings: Size, 0.08 to 0.35 of the frame's height (0.2). Inside, slats, brickwork, pipes or stars
(slats). Mends after, 1 to 60 minutes (15). Cracks with the music, 0 to 1 (0.3).

Built from: the hole's sums in `crates/lumap-sources/src/illusion.rs` (`cavity`), with a ragged
outline and a seat from `crates/lumap-core/src/illusion.rs`; the wall's lightness from
`albedo_luma`; level rails for the crumbs; `physics/balls.rs`.

Hard part: not looking like a sticker of a hole. All of it is in the broken edge: vary its width
from 10 to 35 pixels, light it only from the lamp's side, and throw its shadow onto the slats.

Walking away: 4 cm of wall and slats just behind hold to about 45 degrees. The deep light has no
edge that could be seen to slide.

Done when: renders with the lamp left and right light opposite edges; every crumb that lands is on
a scanned ledge; someone runs a finger along the edge.

Size: medium. Wow: 4.

Added 2026-12-22 (to-do review): what the bar asks of a content piece.

Where it lives: 3D pieces are picked in Design, in the Library under the filter
"Creatures & 3D" (`crates/lumap-app/src/editor/panels/steps/content_features.rs`, `Filter::Creatures3d`; the section
header is in `panels/steps/content.rs`). The Snow dome is the pattern to copy for a piece with
its own settings card (`crates/lumap-session/src/room/snow_dome.rs`, `crates/lumap-app/src/editor/panels/steps/snow_dome_ui.rs`). Tile
pictures are drawn by `panels/steps/room_previews.rs` and `content_previews.rs`.

On a real bedroom wall: a plate-sized patch of the wall looks broken away at eye height: a lit ragged rim, dark slats and a warm glow behind, with a few crumbs lying on the real shelf below. The rest of the wall is unlit.

How it starts and ends: cracks run for a few seconds, the piece falls, the hole stays; it mends after the time set ("Mends after"), crumb by crumb, and by morning by itself. Switched off, it mends at once in 2 s. The bass loosens crumbs and a big hit breaks a corner (in the text).

The tile: "Loose Plaster", under "Creatures & 3D". Its picture: a ragged hole in a wall with wooden slats and warm light behind.

UI/UX: the person finds it as a tile and puts it on the wall with one click, like every other
tile; a hover line says the pitch in one sentence. The settings named above are sliders and
choices on its card, each with an accessible name (`labelled_by`, `from_label`) and a parameter
address in `lumap-core::project` so OSC, MIDI, cues and undo work. With no scan the card says so
in one line with the next step ("Scan the room to let it use your shelf", linking to Rig) and the
piece runs its no-scan form, never an empty wall. Removing the tile is undone with Ctrl+Z. During
a show it draws only inside the projector's picture and never over the blackout. The phone
remote needs nothing new: it is reached wherever tiles already are. A big hit must not flash: the break is a shape change, not a burst of light.

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim.

Safety: no more than 3 flashes a second whatever the music does (cap the beat's answer, as `validate.rs` warns for generators), no full white (cap the brightest part at about a third on pale things, as the task says), and no light aimed where a face would be when a person stands in it: it rests or dims under the beam-dimming rule (`docs/rig/beam-dimming.md`).

Done looks like, added: a UI test in `crates/lumap-app/src/editor/ui_tests/` (beside `room_fx_tests.rs` or
`content_tests.rs`) clicks the tile, sees the piece as the surface's content, changes one setting
by its label and undoes it; the software render of one fixed moment is a golden or a checked
picture; the guide (`docs/design/creatures-and-illusions.md`) gets a section with a picture and
`CHANGELOG.md` a line under Unreleased.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-loose-plaster.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
