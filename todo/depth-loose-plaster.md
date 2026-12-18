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

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-depth-loose-plaster.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
