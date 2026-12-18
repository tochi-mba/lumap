---
id: linear-light-by-default
title: Decide whether new shows mix in linear light, after seeing it on the wall
status: later
priority: 3
area: render
files: [crates/lumap-core/src/project/output.rs, crates/lumap-render/src/software.rs]
depends: []
added: 2026-12-15
---

Split from overhaul-p8-linear-gpu-render-graph. Mixing in linear light (Rgba16Float composite) is done and tested against the software renderer, as a switch on each projector that is off: it makes a surface at opacity 0.3 come out at 58 percent of full code instead of 30, so switching it on for everybody would change every show already tuned on a wall. What is left needs a person at the wall: compare crossfades, soft masks and the ambient pieces with the switch on and off, measure the frame time on the integrated Intel card with it on (the composite takes twice the memory bandwidth), and then decide whether new shows start with it. If so, only new ones: opened shows keep what they were made with.

Note (2026-12-15, angry-hermann): Seen in drawn pictures: over black a soft mask's edge is harder with the switch on (the fade reaches half its brightness sooner), over white it is softer. If that shows on the wall, fade the mask by what the eye sees and mix the rest in linear light.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-linear-light-by-default.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
