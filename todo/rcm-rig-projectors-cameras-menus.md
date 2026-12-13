---
id: rcm-rig-projectors-cameras-menus
title: Add right-click context menus for Rig projectors, Camera cards/aux slots, and Scan Done preview
status: open
priority: 2
area: rig
files: [crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-13
---
Add power-user right-click context menus across the Rig workspace cards and the Calibration Studio scan results preview.

What & Why:
- Projector cards, Camera cards, Auxiliary camera slots, and Scan Done surface overlays require multi-step sidebar scrolling to perform common actions like renaming, switching display, toggling overlays, rotating/refreshing a cam, or applying post-scan room effects.

Changes:
1. Rig Projector card RCM (`setup.rs`): `Open / close window`, `Identify on projector`, `Rename...`, `Assign display -> ...`, `Overlay -> Off/Grid/Crosshair/White/GreySteps`, `Scan this projector`, `Check position`, `Check glare`, `Toggle on in show mode`, `Delete projector`.
2. Main Camera card & Aux Camera slot RCM (`camera.rs`): `Look through it`, `Rotate left / right`, `Mirror`, `Keep open (hold)`, `Mark busy / release`, `Refresh devices`, `Open Calibration Studio`, and on aux slots: `Assign purpose (SecondView / AudienceView / Follow)`, `Rename...`, `Remove camera`.
3. Scan Done preview & surface list RCM (`done.rs`): `Review in Map`, `Play reveal on wall`, `Try Snow / Trace / Bounce`, `Sharpen unsure spots`, `Fix with Claude`, and toggling `Relief / Focus blur / Unreached shadows / Room features`.

Done looks like:
- Right-clicking projector cards, camera slots, and Scan Done results surfaces responsive native context menus covered by `egui_kittest` tests.
