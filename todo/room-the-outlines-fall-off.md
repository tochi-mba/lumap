---
id: room-the-outlines-fall-off
title: New room effect: The outlines fall off, and pile up on the real shelf
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-session/src/room/solids.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: The room is drawn in light along its real edges, then one end of a line comes loose,
swings, and the whole outline of your door drops and piles up on the shelf below.

The moment: The first one to go, with a bounce. Then the drop in the song, and the room has no
outlines left. The second thing: they climb back and fit exactly.

How it works: Each edge chain is a rope pinned in place. Coming loose unpins it from one end; it
then falls, swings, lands on real ledges and slides off their ends. After a rest the lines crawl
back up along their own path and snap home. A beat loosens one; a trigger pull loosens everything
in reach of the controller. It reads edges, ledges and depth steps. No music: one lets go every
few seconds. It ignores people: a rope on a shoulder that moved away 1.5 s ago gives the trick
away. No scan: a door and a shelf of its own, so the tile still shows something.

Settings: How loose (share off the wall at once, 0.1 to 1, default 0.3); weight (string, rope,
chain); tidy up after (5 to 60 s, default 15); music.

Built from: the chains of `crates/lumap-vision/src/trace.rs` (private today), `structure` and
`seal` in `crates/lumap-session/src/room/solids.rs`. The rope solver is new and is used again by
The draught.

Hard part: Edges come in broken bits, and falling bits look like dropped noodles. Join chains
whose ends are within 8 px and 15 degrees, and leave out anything shorter than 40 px.

Done when: A rope's length stays within 3 % for ten seconds of falling, nothing passes through a
ledge, and every point ends within half a px of where it began (tests).

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-outlines-fall-off.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
