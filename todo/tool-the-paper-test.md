---
id: tool-the-paper-test
title: Set-up tool: The Paper Test, a sheet of paper sets the wall's colour
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/output.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: one surface, then saved for the whole projector.

Pitch: Hold a sheet of white paper in the marked box and pick "one or two", like at the optician,
until the paper disappears into the wall.

The moment: The sheet in your hand vanishes.

How it works: The box is lit plain white, and paper is the same white in every house. The wall
round it is lit with a correction, one guess on the left half and another on the right. You press
the side that hides the paper better. Each answer halves what is left to try in brightness, warm
to cool, and green to pink; about nine presses end it. What remains is exactly the light that
makes your beige or grey wall look white, so films and pictures keep their colours. No camera is
used, on purpose: phones correct colour by themselves and cannot be trusted with this.

Settings: `Where` (which surface, default the one selected); `Keep brightness` (on/off, default
on: never lowers the light under 60 %).

Built from: `ColorAdjust::gain` in `crates/lumap-core/src/project/output.rs`; stands beside
`measure_output_color_gain` in `crates/lumap-session/src/state/editor_ops.rs`, and shows how far
the two agree.

Hard part: Paper held off the wall casts a shadow and gives itself away by its edge. Ask for it
flat on the wall with two bits of tape, and draw a soft 10 px dark line round the box so the real
edge is hidden.

Done when: a made-up viewer who always answers truly is led to within 3 % of the right gain on ten
wall colours; on the rig, a photo where the paper has to be pointed out.

Size: small. Wow: 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-the-paper-test.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
