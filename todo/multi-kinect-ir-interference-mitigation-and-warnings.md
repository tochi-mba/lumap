---
id: multi-kinect-ir-interference-mitigation-and-warnings
title: Detect and mitigate Kinect v1 830 nm IR speckle interference across overlapping sensors
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/depth_input.rs, crates/lumap-app/src/editor/panels/steps/kinect_ui.rs, tools/lumap-kinect-bridge/KinectV1Backend.cs]
depends: [multi-kinect-simultaneous-enumeration-and-roles]
added: 2026-12-30
---

**What:** Detect structured-light IR speckle cross-talk when two or more Kinect v1 sensors illuminate the same wall simultaneously, warn the user with aiming guidance (noting that Kinect v1 + Kinect v2 has zero cross-talk), and apply confidence-weighted temporal/spatial depth blending.
**Why the user would notice:** Two Xbox 360 Kinects both project 830 nm dot patterns; where their beams overlap head-on, depth dropouts spike (`UnknownDepth = -1`). Detecting that automatically prevents mysterious noisy depth holes and tells the user how to fix the angles.
**How:**
- Track per-sensor invalid/dropout pixel ratio (`depth_mm == 0`) inside overlapping projector regions and compare against baseline single-sensor dropout when a second v1 sensor is enabled.
- Note explicitly in the UI when a pair is `v1 + v2` (structured-light vs time-of-flight: zero IR cross-talk).
- Add optional temporal median smoothing and invalid-hole fallback from the non-interfered sensor (plus an opt-in alternating IR emitter mode via `ForceInfraredEmitterOff` in `KinectV1Backend.cs` for static-scene scanning).
**UI/UX:** Calm warning pill on the Camera card only when overlapping v1 sensors show elevated dropout, suggesting either angling them apart or pairing a v1 with a v2.
**Done when:** Unit tests verify elevated overlap dropout triggers the v1-vs-v1 interference notice, never triggers for v1 + v2, and confidence-blending selects the clean depth measurement when one sensor drops out.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- Kinect v1 IR interference note and v1 + v2 compatibility.
  - `docs/rig/several-cameras.md` -- placing multiple Kinect v1 sensors.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for two overlapping Kinect v1 sensors.
