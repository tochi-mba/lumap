---
id: camera-ir-flip-and-multicam-false-move-guards
title: Prevent IR day/night flips and lighting changes from causing false move alerts
status: open
priority: 2
area: camera
files: [crates/lumap-vision/src/ir_detect.rs, crates/lumap-vision/src/placed.rs, crates/lumap-vision/src/exposure.rs, crates/lumap-app/src/editor/moved.rs, crates/lumap-app/src/editor/moved_tests.rs, crates/lumap-session/src/eyes/trust.rs]
depends: []
added: 2026-12-30
---

**What:** Integrate IR cut-filter flip detection (`ir_detect.rs`) and exposure/contrast checks (`exposure.rs`) into `moved.rs` and `placed.rs` so camera color-to-IR switches, IR LED glare, and mixed daylight transitions do not trigger false "camera moved" or "projector shifted" warnings across single- or multi-camera rigs.
**Why the user would notice:** When a security/night-vision webcam flips its IR cut filter at dusk, reflectivity flips across fabrics, posters, and walls while the camera never moved a millimetre. Currently `observe_camera` only checks `mean_diff >= 12.0`, so local contrast inversions can trick `diagnose_multicam_move` into reporting `ProjectorMoved` or `CameraMoved`.
**How:**
- Check `ir_detect.rs` state transitions in `moved.rs` and `eyes/trust.rs`; when a camera switches between color and monochrome/IR, pause move-triggering for a settle window and re-evaluate against gradient-magnitude/orientation correlation (polarity-invariant) rather than raw signed edges.
- Guard `placed.rs` / `observe_camera` against saturated auto-exposure swings (`exposure.rs`) and single-wall sunbeams where brightness jumps locally instead of globally.
- Require polarity-consistent shift agreement across multiple cameras before emitting `MoveCause::ProjectorMoved` or firing `note_rig_moved`.
**Done when:** Unit tests verify color-to-IR flip, IR glare hotspot, and moving daylight patch do not report `ProjectorMoved` or `CameraMoved`, while real projector/camera moves still fire promptly.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- `docs/rig/camera.md` -- document IR cut-filter day/night transitions and false-move protection.
