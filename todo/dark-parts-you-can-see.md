---
id: dark-parts-you-can-see
title: One measurement fits the picture's dark end to this wall in this room's light
status: open
priority: 3
area: render
files: [crates/lumap-core/src/project/output.rs, crates/lumap-render/src/scene.rs, crates/lumap-render/src/software.rs, crates/lumap-render/src/shaders/post.wgsl, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: []
added: 2026-12-15
---

The plan: Dark parts you can see.

**What.** One measurement that fits the picture's dark end to this wall in this room's light.

**Why the user would notice.** Night scenes show their shapes instead of a grey slab. And lumap
says when a curtain would do more than any setting.

**How.** With the camera still, show nine greys inside the scan's outline, one photo each, then
black. Fit the curve from code to light. Find the first grey the room's light does not swallow
(over black by 3 times the camera's noise). Set the projector's `gamma` from the fit, and a new
`floor`: `v' = floor + (1 - floor)
* v`, for lit dots only. Black stays black, so the projector's rectangle does not appear. Say the
  result in words: "White is 40 times brighter than black here now. A darker room gives deeper
  black." `room_light` then moves the floor during the evening, slowly.

**Files.** New `crates/lumap-app/src/editor/lab/greys.rs`,
`crates/lumap-core/src/project/output.rs`, `crates/lumap-render/src/{scene,software}.rs`,
`post.wgsl`, `panels/steps/setup.rs`.

**Needs.** A scan. Black levels between several projectors belong to
`scan-sets-up-several-projectors`.

**Risk and fallback.** Phones change their exposure by themselves. Keep one white corner in every
photo as a yardstick and throw photos out where it moved. If too few are left, say so and change
nothing.

**Done when.** A made-up camera with room light finds the floor within one step, and GPU equals
reference.

**Size:** medium. **Value:** 3. **Sure:** 3.

Read from the code on 2026-12-15, not run on the rig: line numbers may have moved. 'Tried' means
ffmpeg and ffprobe were run on small made-up films.

## Docs & ADRs to update

- User documentation pages:
  - `docs/get-started/window.md` -- check whether workspace overview, workflows, or shortcuts changed.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-dark-parts-you-can-see.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
