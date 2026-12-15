---
id: action-camera-slot-keeps-its-adapter
title: Adding an action camera writes down which Wi-Fi adapter it is on
status: open
priority: 2
area: camera
files: [crates/lumap-app/src/editor/panels/steps/camera_wifi.rs, crates/lumap-sources/src/live_input/actioncam_wifi.rs]
depends: []
added: 2026-12-15
---
lumap now connects from the adapter a slot names and tells two action cameras apart by it, but 'Add (network) as a camera' always saves adapter: None, because list_adapters leaves WifiAdapter::ipv4 empty. So two action cameras still need the show file edited by hand. Both cameras hand out addresses on the same subnet, so two adapters can even be given the same one: the adapter's own name or index has to be kept too, and the case said plainly. Done: the slot added from a joined network holds that adapter, a test with literal netsh text for two joined adapters gives two different stream keys, and two equal addresses are refused in words.
