---
id: the-network-camera-password-is-remembered
title: The network camera's password is remembered, safely
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_wifi_netcam.rs]
depends: []
added: 2026-12-21
---
Passwords stay in memory for this session only, so somebody with a network camera types it again every time lumap starts, and a room that starts with the computer has no camera. Offer 'Remember it on this computer', in Windows' own credential store (Keychain and Secret Service elsewhere), never in a show or settings file, never in a log, with Forget. Ask what to do when the camera refuses it. The Home Assistant token can move there too.

## Docs & ADRs to update

docs/rig camera page and the privacy page.
