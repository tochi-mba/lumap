---
id: media-the-film-leaks-out
title: Project Media: The film leaks out, its light spills over the furniture around it
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/live_input/spout.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life]
added: 2026-12-15
---

Pitch: A film plays on the wall and its light spills over the real furniture around it.

The moment: The train goes past on screen and its light runs along the shelf, the lamp and the
door frame, out of the picture.

How it works: The colours at the film's rim reach outward. The sides of real things that face the
film take that colour, and their edges catch it. When the picture pans, the light on the edges
runs the same way. It works with your own films, GIFs, the camera, and the picture of a program
that shares itself through Spout, so a game on your monitor can light the room round the monitor.
The second thing you notice: near things light first and far ones a moment later. No scan: a soft
glow round the surface. Music and people are not needed. Kept: nothing. It never takes a picture
from a program that has not shared it, and does not work round copy protection.

Settings: Reach 10 to 100 % of the wall (50); Strength 0 to 100 % (50); Edges or glow 0 to 100 %
(60 towards edges); Follow the motion, on or off (on).

Built from: `SourceSet::frame` in `crates/lumap-sources/src/source_set.rs`, `RoomFields`
(`edge_dt`, `relief_grad`), `crates/lumap-sources/src/live_input/spout.rs`.

Hard part: Films flash. Cap how fast the spilled light may change, and allow at most three large
changes a second whatever the film does. Keep a dark gap beside the film so it does not look
washed out.

Done when: a film with a red left rim lights only the left in red; a black and white strobing film
never gives more than three changes a second outside the film.

Size: medium. Wow: 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-the-film-leaks-out.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
