---
id: creature-light-thief
title: New creature: Light Thief, it steals the 4 out of the clock on your wall
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/ambient_post.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: A small quick creature reaches into the clock on your wall, pulls out the 4, and runs off
along the shelf with it.

The moment: The clock really has a hole in it. The thief puts the digit back twenty seconds later,
crooked, looks at it, and straightens it.

How it works: A low, long-armed shape about 90 pixels tall with one striped tail, drawn like Mote
from blended shapes. It picks something small and bright from another piece on the wall: a digit,
a star, a petal, a tile. That cell is taken out of the piece's own picture, so whatever lies
behind shows through, and the same pixels travel in its arms. It climbs, leaps and hides behind
cover like anyone else, stashes the thing behind the door, and always brings it back. It works at
night, more often when nobody has moved for a while, and freezes with the loot above its head if
somebody walks in. In the middle of a loud song it steals on the bar. With no scan it runs along
the top of the surface next to its victim. With nothing to steal it sulks at the end of the ledge.
If the *Lamplighter* is up, it takes one of his lamps and he walks over to get it back.

Settings: How often, 0 to 12 times an hour (3). Keeps it for, 5 to 60 seconds (20). May steal
from, a list of pieces (clocks and looks; never notifications, timers, the breath pacer or the
to-do list).

Built from: `crates/lumap-sources/src/ambient_post.rs` (where a piece's frame is already changed
after drawing), `crates/lumap-sources/src/source_set.rs`,
`crates/lumap-sources/src/timepiece/mod.rs` (where a digit is), each surface's warp to carry the
cell onto the wall, roads and cover.

Hard part: the hole and the stolen copy must be the same pixels at the same moment. Take both from
one frame, and keep the hole open in the clock even when the minute changes, so the clock shows
the new time with a digit missing.

Walking away: right from everywhere.

Done when: a test takes a cell, checks the hole is clear and the copy is identical, and that after
the set time the frame equals the untouched one; the clock is whole at least 95 percent of any
hour.

Size: large. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-creature-light-thief.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
