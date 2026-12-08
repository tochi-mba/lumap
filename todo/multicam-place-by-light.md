---
id: multicam-place-by-light
title: Placing a second camera: the projectors light what the main camera cannot see
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/camera.rs, crates/lumap-vision/src/correspondence.rs]
depends: [multicam-cameras-card]
added: 2026-12-08
---
After adding a second view, project in signal colour every projector pixel no Main pixel reaches; the sheet says 'Point the new camera at the lit patches', its live thumbnail confirms, Done runs a coarse scan of that camera only and says what it adds ('sees 18% the wall camera cannot; agrees within 0.4 px'). See docs/plans/multi-camera.md.
