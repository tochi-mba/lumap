---
id: scenes-drawn-the-story-six
title: The six story looks are drawn by lumap instead of shown from AI-made pictures, and no name leans on a film studio
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/generator/scenes_odyssey.rs, crates/lumap-core/src/project/source_types.rs]
depends: []
added: 2026-12-15
---

ghibli_workshop (Clockmaker workshop), neon_subway, paper_forest, ukiyoe_storm, stained_glass_waltz and stopmotion_village were copied from an AI tool's folder on 2026-12-09. Same choice as scenes-drawn-first-four.

How: draw each scene in code, as the other generators are, so that it moves, fills any size of surface and asks for no picture. It need not copy the old picture: keep the idea its name promises (a window with rain, a moon with gold in its cracks) and make it stronger. Judge it from stills at three times, on a tall surface and a wide one, and beside the old one: it ships only if it is at least as good to look at. Dark edges stay black, so no rectangle shows on the wall.

Never lose a show: the look names, the generator names in the project file and their parameters stay, so a show that names one opens and plays. A test opens a literal old file for each.

No people: a workshop whose clocks tick, a forest of cut paper in layers that shift as the light moves, a storm in flat waves of our own drawing, a window of coloured glass lit from behind. Where "ghibli" is in a name in the code, rename it and read the old spelling as an alias.

Done when: `assets/scenes/` holds no picture, the looks are drawn, old shows open, the test for SOURCES.md still passes, and the previews are retaken.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-scenes-drawn-the-story-six.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
