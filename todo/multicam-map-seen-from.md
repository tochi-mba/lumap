---
id: multicam-map-seen-from
title: Map step: see and edit outlines from any camera
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map.rs]
depends: [multicam-scan]
added: 2026-12-08
---
A 'Seen from' switch: Main, each other camera, Projector. Outlines drawn and dragged in any view, mapped through the projector; areas seen only by another camera hatched in Main's view. Done: ui test drags a corner in the side view and the surface moves. See docs/plans/multi-camera.md.
