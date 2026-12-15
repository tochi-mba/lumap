---
id: preflight-asks-before-spending-a-picture
title: Opening Pre-Flight does not use up an action camera's one live picture unasked
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/scan/preflight.rs]
depends: []
added: 2026-12-15
---
Pre-Flight opens every extra camera as soon as the Calibration Studio is open, so a slow phone is awake in time. For an action camera that asks for the one picture it gives each time it is switched on, so looking at the studio and leaving the camera's Wi-Fi costs a trip to take its battery out. Its card in the Rig says the cost first; Pre-Flight does not. Done: Pre-Flight shows an action camera that has not been asked yet as 'not asked yet' with a button that asks, the others still open by themselves, and a UI test counts the opens.
