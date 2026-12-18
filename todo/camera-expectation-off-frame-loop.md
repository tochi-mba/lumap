---
id: camera-expectation-off-frame-loop
title: Take the camera's expected pictures and the wall check off the frame loop
status: open
priority: 3
area: render
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/lab/images/mod.rs, crates/lumap-render/src/gpu_read.rs]
depends: []
added: 2026-12-15
---

Best done in the same change as what-the-camera-should-see, which needs the same pictures.

Split from overhaul-p8-linear-gpu-render-graph. Four places still draw a scene with the software renderer on the frame loop itself: LumapApp::shadow_inputs (room::expectation, 160x90, up to two scenes a projector), LumapApp::spot_inputs (room::brightest, drawn at 320x180), Editor::preflight_wall_now, and the lab's companion view. Each blocks the frame while it draws. SceneReader::ask with PendingPicture::wait on a worker is the way off it, as the room view and the companion's remote picture do now. The expectation is two steps (the backlit scene is built from the first picture's luma), so both steps belong on the worker, and shadow_inputs has to go on with the last expectation until the new one is in: never an empty one, or every shadow effect restarts (see the comment in shadow_inputs).

Done looks like: no software::render_at on the frame loop outside tests, and the room_effects and spot tests still pass.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-camera-expectation-off-frame-loop.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
