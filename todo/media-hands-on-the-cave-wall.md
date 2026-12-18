---
id: media-hands-on-the-cave-wall
title: Project Media: Hands on the cave wall, blown ochre round your real hand
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/gestures.rs, crates/lumap-vision/src/hands.rs, crates/lumap-vision/src/paint/mod.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: [media-bring-it-to-life, catch-a-still-shadow]
added: 2026-12-15
---

Pitch: Press your hand to the wall, red ochre is blown around it, and when you take it away your
hand is still there.

The moment: The shape of your own hand, bare wall in a cloud of red, the way people made them in
caves.

How it works: An open hand held still for a second starts the spray: specks of red light gather
round it for two seconds. The print is drawn from the 21 points the hand tracker gives, so it has
your proportions. The second thing you notice: everyone who came before is there too, flickering
as if by firelight, with the date beneath. Cover any old print with any hand and it warms to gold.
No hand models or camera: the shadow's outline is used, or prints are stamped from the app. No
people: the prints glow low. No music needed. Kept: the points and the date, with the show, until
cleared; no picture and no name, and prints are never matched to people.

Settings: Colour: ochre, charcoal, white (ochre); Prints kept 1 to 60 (30); Show dates (on);
Firelight 0 to 100 % (40).

Built from: `HandPose` in `crates/lumap-vision/src/gestures.rs`,
`crates/lumap-vision/src/hands.rs`, `crates/lumap-vision/src/paint/mod.rs`, `Seen::shadows`.

Hard part: A hand on a far wall is small in the camera's picture. Under about 40 px, fall back to
the shadow's outline, and refuse a blurred one kindly.

Done when: a test draws a print from known points within 3 px, and a new print never covers an old
one.

Size: medium. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-media-hands-on-the-cave-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
