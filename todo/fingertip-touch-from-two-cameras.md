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

Added 2026-12-22 (to-do review).

Where it lives (seen by grep): `TouchCueTrigger`, `classify_two_view_hand_touch` and
`SurfacePlane3d` in `crates/lumap-vision/src/touch.rs`; `StereoRoom::in_metres` in
`crates/lumap-vision/src/stereo_pose.rs`; `room3d` in `crates/lumap-session/src/scan/room3d.rs`; the camera worker
in `crates/lumap-app/src/editor/live_camera.rs`; hand marks on the camera card in `crates/lumap-app/src/editor/panels/steps/hand_marks.rs`.

UI/UX:
- Where: on a surface's card in Design, a row "When touched" with a list of the cues by name
  and "Nothing" (accessible name "When touched, for <surface>"). It is shown only when two
  cameras see the wall; with one, the row says "Needs a second camera" with a link to
  `docs/rig/several-cameras.md`.
- The distance between the cameras: a field on the camera card in Rig, "The cameras are
  [ ] cm apart", with the hover line "Measure with a tape from lens to lens. lumap cannot
  work this out." Empty means touch is not offered, with that reason. Nonsense values (0,
  over 10 m) are refused with words.
- A "Try it" line on the card lights when lumap sees a touch ("Touched" in words), so the
  person can test without firing the cue. The measured delay is said: "A touch is seen about
  0.5 s later with this camera."
- A touch fires once; holding the finger there does not repeat it; a hover does nothing.
- During a show the touch works and nothing is drawn on the projector to show it. When the
  camera does not see the wall it rests, per `every-feature-asks-the-camera-first`.
- The cue choice is in the show file (optional field) and is one undo step. Experts: say
  the OSC message sent on a touch, if one is.
- Guide: `docs/interactive/hands.md` or `zones-and-gestures.md`; `CHANGELOG.md` line; a
  `tryout/` card for the real wall.

Done looks like, added to the app test: a UI test picks a cue in "When touched" and, with
two fake cameras, sees the cue go live once.

Split when taken: hand tracking on the second camera with the time match (no UI); then the
distance field, the plane and the cue per surface.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-details.md` -- scan internals, depth/lens estimation, and diagnostics.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-fingertip-touch-from-two-cameras.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
