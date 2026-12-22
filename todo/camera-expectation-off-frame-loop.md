---
id: camera-expectation-off-frame-loop
title: Take the camera's expected pictures and the wall check off the frame loop
status: open
priority: 3
area: render
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/lab/images/mod.rs, crates/lumap-render/src/gpu_read.rs, crates/lumap-session/src/state/wall_check.rs]
depends: []
added: 2026-12-15
---
Best done in the same change as what-the-camera-should-see, which needs the same pictures.

Split from overhaul-p8-linear-gpu-render-graph (not on the list: a phase of docs/plans/lumap-2.0-overhaul.md). Four places still draw a scene with the software renderer on the frame loop itself: LumapApp::shadow_inputs (room::expectation, 160x90, up to two scenes a projector), LumapApp::spot_inputs (room::brightest, drawn at 320x180), Editor::preflight_wall_now, and the lab's companion view. Each blocks the frame while it draws. SceneReader::ask with PendingPicture::wait on a worker is the way off it, as the room view and the companion's remote picture do now. The expectation is two steps (the backlit scene is built from the first picture's luma), so both steps belong on the worker, and shadow_inputs has to go on with the last expectation until the new one is in: never an empty one, or every shadow effect restarts (see the comment in shadow_inputs).

Done looks like: no software::render_at on the frame loop outside tests, and the room_effects and spot tests still pass.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `shadow_inputs` (about line 126) and `spot_inputs` (about
187) in `crates/lumap-app/src/editor/live_camera.rs`; `expectation` in
`crates/lumap-session/src/room/shadows.rs`; `preflight_wall_now` in
`crates/lumap-session/src/state/wall_check.rs` (about 158; the task's front matter names
`readiness.rs`, where `unplaced_projectors` is); the lab's companion view in
`crates/lumap-app/src/editor/lab/images/mod.rs`; `SceneReader` in
`crates/lumap-render/src/gpu_read.rs` (about 46).

Done looks like, added:
- A test (or an xtask check) that fails when `software::render_at` is called from the
  frame loop's files outside tests, so it cannot creep back.
- A test that a slow reader (a fake that answers after 500 ms) leaves the frame step under
  its budget, and that shadow effects go on with the last expectation meanwhile and do not
  restart.
- Frame time before and after with a shadow effect on two projectors, from the status
  line's cost readout on the same machine, in the pull request.

No new UI. What a person notices: the picture no longer stutters when a shadow effect, a
torch spot or the wall check is on. Two things to keep right for them:
- The wall check (before going live) may now answer a moment later: its button shows
  "Checking..." until the answer is in, and never reports "fine" from a stale picture.
- In a show nothing may wait on the worker: if the picture is late, the last one is used.

Docs: none for users unless the wall check's words change; CHANGELOG under Changed
("smoother with shadow effects").

Size: one change. `what-the-camera-should-see`, named in the first line, is no longer on the list
(done or renamed): check whether its pictures are already made off the frame loop and reuse
that.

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
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U15 and section 3: draw-thread-stops-copying-scans-and-projects touches the same files and says this to-do covers the render beside both; take them one after the other. 'what-the-camera-should-see' in its text is done.
