---
id: a-sent-show-cannot-open-addresses-as-cameras
title: A show someone sends you asks before it opens a camera address on your network
status: open
priority: 1
area: control
files: [crates/lumap-sources/src/live_input/camera/netcam_http.rs]
depends: []
added: 2026-12-21
---
Found by the security review of 2026-12-21. A camera source whose device is an http address goes to the network camera backend, whose first poll sends a GET to it with its query; wakeup_url is another GET. So a sent show can call anything at home that acts on a GET (a relay, a light, a router page) the moment it opens, with no yes.

Ask once per address on this computer, with the same window and the same this-computer.toml as smart-home-token-and-webhooks-in-a-sent-show (build on it, after it lands). An address typed here, found by the camera finder here, or answered before counts as a yes. The owner's own shows with a phone or action camera ask once and then never again, and a camera already allowed must start by itself in a room started with the computer. Until the yes the source says Waiting for you, with a button. Check every other road that opens an address from a show too: streams, video and image sources given as addresses, Spout and OSC targets, widgets, and ffmpeg protocols in a source's path.

## Docs & ADRs to update

docs/rig/camera.md and docs/ambient/automations.md.
