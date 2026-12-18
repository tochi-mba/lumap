---
id: room-view-drawn-by-shader
title: Draw the whole-room view with the Simulated Wall's shader instead of a worker's readback
status: open
priority: 3
area: render
files: [crates/lumap-app/src/editor/room_canvas.rs, crates/lumap-render/src/wall_sim.rs, crates/lumap-render/src/shaders/wall_sim.wgsl, crates/lumap-session/src/state/companion_view.rs]
depends: []
added: 2026-12-15
---

Split from overhaul-p8-linear-gpu-render-graph. The projectors' pictures for the whole-room view and the companion's view now come from the graphics card (lumap_render::gpu_read::SceneReader), but a worker still lays them over the room photo pixel by pixel and, for the room view, blurs them on the CPU, so the room view moves five times a second at 480 pixels wide. WallSimGpu already draws the same thing from uploaded camera-to-projector maps (corr_uvs) at the window's own size every frame. It is not a drop-in: room_canvas::compose and compose_realistic shade differently (no projector gain, shadows from white minus black per projector, up to any number of projectors where the shader takes 4).

Done looks like: room_canvas paints through a callback with no worker thread, compose and compose_realistic stay as the reference a GPU test compares with (LUMAP_REQUIRE_GPU), more than four scanned projectors still all light the room, and the companion's blur, shadow and washout run on the GPU before the readback.

## Docs & ADRs to update

- User documentation pages:
  - `docs/interactive/companion.md` -- AI Companion behavior, privacy tiers, voice, and wall presence.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-view-drawn-by-shader.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
