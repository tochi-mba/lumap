---
id: people-walk-here
title: People walk here: an area you draw that never gets more than 40 % light, with no camera
status: open
priority: 2
area: vision
files: [crates/lumap-core/src/mask.rs, crates/lumap-render/src/scene.rs, crates/lumap-session/src/state/stage.rs]
depends: [beam-over-the-window-dims-by-share]
added: 2026-12-22
---
Item 7. New: nothing like it exists. An area on an output (not on a surface: `Mask` belongs to one and shows or hides) that caps the light at 40 %. The cheapest way in is a `BeamRaster` drawn from the polygon and joined with `beam::both` in `output_scene` (stage.rs:321), so the darker always wins and no shader changes.

It is a new optional field of the show file, with handles, nudging by keys, a name and one undo step: a built change. Capped after everything, so no look, flash or cue passes it. Not during lumap's own test patterns. Split in two if the drawing tool is large: first the field, the cap and the panel row, then the tool on the canvas (editor/canvas.rs and handles/drag.rs are held by the second crew).

Done looks like: a show with the area and no camera reads at most 40 % there under white, in both renderers and in the window; hover 'Never brighter than 40 % here.'; undo takes it away.

The rule for all of these (D1, todo/owner-decisions-2026-12-22.md): unsure counts as somebody there; no change may put more light on a person than before it, unless the text says who decided that; no place may step sharply between light and dark more than three times a second; Blackout wins. Never written first: a second agent reads it and it is built and tested before it lands. Part of somebody-is-in-the-light, whose last note has the audit this rests on.

## Docs & ADRs to update

- `docs/rig/beam-dimming.md`, `docs/ambient/presence.md`, `docs/terms.json`; then `cargo xtask docs`.
- `CHANGELOG.md` and `docs/reference/whats-new/0-16.md` under 0.16.1.
- ADR: none expected.
