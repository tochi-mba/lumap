---
id: camera-password-only-to-its-camera
title: A camera password is sent only to the camera it was typed for
status: open
priority: 1
area: camera
files: [crates/lumap-sources/src/live_input/camera/netcam.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20. A typed camera password is sent over plain HTTP to whatever host the show file's wake-up URL names (netcam.rs 464-489): send credentials only when the hosts match. Find cameras follows any address a network device returns, uncapped (netcam_discover.rs 97-121).

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
