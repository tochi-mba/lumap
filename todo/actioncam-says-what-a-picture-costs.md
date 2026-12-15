---
id: actioncam-says-what-a-picture-costs
title: An action camera says what its picture costs before it starts, and when it needs its battery out
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_slots.rs, crates/lumap-sources/src/live_input/camera/actioncam.rs, crates/lumap-sources/src/camera_hub/mod.rs]
depends: []
added: 2026-12-15
---
The camera gives its live picture to one connection each time it is switched on, and once that ends its own buttons stay stuck until its battery is taken out and put back. lumap now opens the stream once and never closes it, and says the advice when the stream has ended, but: (1) nothing says so before the first 'Look through', where the person could still decide; (2) the card shows the ended state as 'problem' with 'lumap keeps trying', like a phone that will come back by itself; (3) leaving the camera's Wi-Fi (Windows hopping back to the home network) ends the stream the same way and nothing warns of that. Done: a line under an action camera's card before its first picture; its own pill and wording for 'needs restarting' (CameraStatus gets the case, so the lab and the go-live check can tell it from a camera that is only late); a warning when the adapter holding the camera's network is about to be switched.
