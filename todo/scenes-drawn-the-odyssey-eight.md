---
id: scenes-drawn-the-odyssey-eight
title: The eight Odyssey looks are drawn by lumap instead of shown from AI-made pictures
status: open
priority: 2
area: media
files: [crates/lumap-sources/src/generator/scenes_odyssey.rs]
depends: []
added: 2026-12-15
---

abyssal_hallway, orbital_airlock, escher_stairwell, biolum_jellyfish, monolith_rift, floating_saturn, nocturnal_alley and tesseract_prism were copied from an AI tool's folder on 2026-12-09. Same choice as scenes-drawn-first-four.

How: draw each scene in code, as the other generators are, so that it moves, fills any size of surface and asks for no picture. It need not copy the old picture: keep the idea its name promises (a window with rain, a moon with gold in its cracks) and make it stronger. Judge it from stills at three times, on a tall surface and a wide one, and beside the old one: it ships only if it is at least as good to look at. Dark edges stay black, so no rectangle shows on the wall.

Never lose a show: the look names, the generator names in the project file and their parameters stay, so a show that names one opens and plays. A test opens a literal old file for each.

Easy ones first: the tesseract, Saturn, the jellyfish and the airlock are shapes that are better moving than still. The stairwell must be our own impossible stairs and follow no artist's print.

Done when: the eight JPEGs are gone, the looks are drawn, old shows open, and the previews are retaken.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
