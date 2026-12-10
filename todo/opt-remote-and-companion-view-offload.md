---
id: opt-remote-and-companion-view-offload
title: Throttle remote snapshots, offload companion view PNG encoding, and cache QR/HTTP images
status: open
priority: 1
area: control
files: [crates/lumap-control/src/web/mod.rs, crates/lumap-app/src/editor/state/control.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/state/companion_view.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/lab/images.rs]
depends: []
added: 2026-12-10
---
Wrap RemoteState in Arc inside RemoteServer, cache lan_ip, and throttle poll_remote publishing to 4 Hz while caching companion_zones_json and companion_events_json and skipping companion JSON when disabled. Check throttles before cloning live camera RGBA, cache RoomOptics on ScanData, and offload maybe_publish_companion_view software rendering and fast PNG encoding onto a background worker thread. Cache QR code textures in controllers.rs and optimize lab PNG compression and L8 grayscale encoding.
