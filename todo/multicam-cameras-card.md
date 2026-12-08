---
id: multicam-cameras-card
title: Setup's Cameras card: a row per camera with role, status, and an Add sheet
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: [multicam-model]
added: 2026-12-08
---
Replace the one Camera card with a list: live thumbnail, chosen name, role pill, one plain status line (lag, fps, busy, held by another app, needs a second Wi-Fi adapter), Look and a menu (role, rename, remove). Add a camera: webcams and phones first; the action camera tab comes with multicam-actioncam-wifi. Roles are offered as what you want done. Done: ui_tests drive adding, renaming and changing role, every control named. See docs/plans/multi-camera.md.
