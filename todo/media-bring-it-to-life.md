---
id: media-bring-it-to-life
title: Bring it to life: the part of the Library that turns your own pictures into something in the room
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/library_menu.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-session/src/room.rs]
depends: [phone-films-just-work]
added: 2026-12-15
---

Groundwork for the Project Media ideas. A new header, Bring it to life, in the media part of the
Library with one tile per idea: click the tile, pick the picture, two clicks. The same names go in
a media tile's right-click menu.

What runs them: one new source kind beside Room: a projector, the content it uses, and which
treatment. It runs on the same kind of thread as RoomSource and reads the same scan, shadows,
beats and motion, but draws at half the projector's size or better, because a third is too soft
for photos.

Cutting out: a new cutout.rs in crates/lumap-vision/src, built on features/contours.rs.
Transparent PNGs are used as they are, plain backgrounds are removed, a busy photo gets a rounded
card edge.

Privacy, the same for every one: nothing is sent anywhere. Everything kept is in <show>.media/
beside the show file, and Delete everything I brought empties it. Nothing is shown or kept until
the person chooses it, and each tile says in one line what it keeps and for how long. Nobody is
ever recognised: no face matching, no hand matching.

Done when: one treatment goes end to end (Something is behind the wardrobe is the smallest), a
test empties the folder, and a show moved to another folder still finds its pictures.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-bring-it-to-life.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
