---
id: opening-action-camera-is-not-asked
title: An action camera lumap is opening reads as opening everywhere, not as not asked
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/actioncam.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21. actioncam::life() says NotAsked while open holds the camera's lock; lumap-app (camera_light.rs about 115, camera_slots.rs about 251) reads that and may offer to ask the camera during those seconds, which can spend its one stream. actioncam::opening(device) exists now (the camera finder uses it): add Life::Opening or have the callers check it. A probe already running when lumap starts opening is not handled either.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
