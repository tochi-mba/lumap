---
id: fingertip-touch-from-two-cameras
title: Touching a surface with a finger starts a cue, seen by two cameras
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/touch.rs, crates/lumap-session/src/scan/room3d.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: []
added: 2026-12-15
---

Split from stereo-camera-poses-from-scan. The poses exist (ScanData::room3d()) and stereo_pose_tests.rs shows a finger on a box firing TouchCueTrigger and one 15 cm in front not. Left: hand tracking on the second camera's frames (on its own thread, the hub's stream, never a second open), the two pictures matched in time by each camera's measured lag, a field for the distance between the cameras measured by hand (StereoRoom::in_metres; a scan cannot measure it and lumap must not guess), the surface's plane from the room's points, and a cue to pick per surface. Guess: a phone's lag of half a second makes a tap feel late, so say the delay. Done: an app test with two fake cameras where a touch fires the cue once and a hover does not.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-fingertip-touch-from-two-cameras.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
