---
id: media-it-finds-the-paper
title: Project Media: It finds the paper, your picture jumps onto any blank sheet you put up
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/vision.rs, crates/lumap-app/src/editor/placed_check.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: Put up any blank sheet of paper and one of your photos or films jumps onto it, square to
its edges.

The moment: A friend asks "what if I put one here?" and presses a sheet to the wall. A soft beam
sweeps the room, crosses the paper, stops, and a holiday appears on it, exact to the edge.

How it works: When something moves and then stops, a narrow beam crosses the wall for two seconds
while the camera looks. Anything four-cornered and paler than it was in the scan is a new sheet. A
thin light then runs round it and is measured, to correct the corners. Tall sheets get tall
photos, and films take the biggest sheet. The second thing you notice: take a sheet down and its
picture flutters to the floor. No scan: the tile offers one. Nobody in the room: pictures change
slowly and the beam rests. Music is not needed. Kept: each sheet's four corners, with the show; no
camera picture.

Settings: Photos and films (a folder or a choice); Seconds per picture 5 to 300 (30); Look for
paper when something moves, or only when I press (when something moves); Brightness 20 to 100 %
(70).

Built from: `find_surfaces` in `crates/lumap-vision/src/find/mod.rs`, `outline.rs`
(`line_offsets`, `corrected`), `RoomMotion` in `crates/lumap-session/src/vision.rs`, the
white-then-black check in `crates/lumap-app/src/editor/placed_check.rs`.

Hard part: A sheet leaning on a shelf stands in front of the wall, so the scan's map is wrong
there. Trust the map only for a first guess, then correct by the measured line, twice. A late
phone camera is fine: the beam waits until the camera shows it, as a scan does.

Done when: a made-up room with three added sheets and one white cupboard finds the three and not
the cupboard, within 2 projector px; on the rig a new sheet has its picture within 8 seconds.

Size: large. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-it-finds-the-paper.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
