---
id: camera-startup-and-lab-use-the-main-camera
title: Starting lumap and the lab use the camera that has the Main role
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/startup_plan.rs, crates/lumap-app/src/editor/lab/rig.rs, crates/lumap-core/src/project/camera.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `camera_for(CameraRole::Main)` in `project/camera.rs` looks at the cameras' roles first and at the old `camera.device` second. `startup_plan.rs` and `lab/rig.rs` read `camera.device` directly.

**What a person meets.** With the main camera chosen by its role only, lumap may not bring it back after a restart, and a lab check may say there is no camera or use another one.

**Done looks like.** Both ask for the Main role. Tests: a show whose main camera is only in `views` is planned, restored and named by the lab's rig answer; an old show with only `device` works as before. Search for other direct readers of `camera.device` in production code and list or fix them.

**UI/UX.** No new control. The camera card, the lab and the start all name the same camera. The phone does not change. Nothing of this is ever drawn on the projector.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/rig/several-cameras.md`, `docs/developers/lab.md` if its answer changes.
- `CHANGELOG.md` and the 0.16.1 notes (`docs/reference/whats-new/0-16.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.
