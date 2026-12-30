---
id: multi-kinect-rig-map-and-live-frustum-ui
title: Add multi-Kinect rig map, health pills, per-v1 tilt sliders, and wave identification UI
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/panels/steps/kinect_ui.rs, crates/lumap-app/src/editor/live_kinect.rs, crates/lumap-app/src/editor/ui_tests/kinect_ui_tests.rs]
depends: [multi-kinect-simultaneous-enumeration-and-roles, multi-kinect-projector-space-3d-point-cloud-fusion]
added: 2026-12-30
---

**What:** Provide a clean Camera-card overview when multiple Kinects are connected: per-sensor health/FPS/USB-bandwidth pills, role selector, independent Kinect v1 tilt slider + Level button, fused top-down coverage/frustum map showing blind spots, and an "Identify" action (gentle tilt nod on v1 or wave highlight on v2) so users know which physical bar corresponds to which row.
**Why the user would notice:** With two or three identical Xbox 360 Kinects plugged in, users need an instant way to tell which physical sensor is which, see where coverage overlaps or leaves blind spots, and adjust each sensor's tilt without guessing.
**How:**
- Keep single-Kinect UI untouched and compact; expand into a clean per-sensor list only when `sensors.len() >= 2`.
- Draw a lightweight top-down 2D coverage frustum widget from each aligned sensor's `SE(3)` pose and FoV, highlighting overlap zones (and v1 IR interference risk in amber).
- Add an `Identify` button that triggers a small safe reversible nod (for example `+3 deg` then back, respecting motor cooldown) on v1 or pulses that sensor's depth preview border.
**UI/UX:** Plain-English labels registered in `docs/ordinary-names.txt`, keyboard-accessible controls with unique AccessKit roles/labels, and headless `egui_kittest` coverage.
**Done when:** Headless UI tests verify rendering two sensors with independent roles, health pills, per-v1 tilt controls, top-down frustum map, and the Identify button action dispatch without ambiguous AccessKit queries.
**Size:** medium. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/camera.md` -- multi-Kinect controls and coverage map.
  - `docs/rig/several-cameras.md` -- identifying sensors and fixing blind spots.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt`.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` card for two-Kinect rig UI and Identify action.
