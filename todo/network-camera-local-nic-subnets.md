---
id: network-camera-local-nic-subnets
title: Search all local Wi-Fi and Ethernet adapters when finding network cameras
status: open
priority: 2
area: camera
files: [crates/lumap-sources/src/live_input/camera/netcam_discover.rs, crates/lumap-sources/src/live_input/camera/mod.rs, crates/lumap-app/src/editor/panels/steps/camera_wifi.rs]
depends: []
added: 2026-12-29
---
When a computer has more than one active network adapter (for example Wi-Fi plus Ethernet, or a VPN default route alongside local Wi-Fi), ONVIF WS-Discovery bound only to the unspecified socket can send probes out the wrong interface and miss cameras on the other local subnet.

Add `discover_lan_cameras_on_interfaces` to fan WS-Discovery probes out across every unique valid local IPv4 adapter (excluding unspecified and multicast addresses, skipping adapters that fail to bind unless all fail), deduplicate replies by `(host, xaddr)`, and resolve each camera's SOAP `GetStreamUri` through the adapter that heard it within the shared `RESOLVE_BUDGET`. Wire `WifiTools::default()` to enumerate `NicKind::Lan` IPv4 addresses via `lumap_control::web::nics` when no explicit bind address is given, falling back to the default route when none are listed.

Done: unit tests verify multi-socket fan-out, deduplication across interfaces, and empty/invalid-IP fallback, and `docs/rig/camera.md` (or Wi-Fi cameras guide) mentions searching all local adapters.

## Docs & ADRs to update

- User documentation pages: `docs/rig/wifi-cameras.md` or `docs/rig/camera.md` (note that **Find cameras** searches all local Wi-Fi and Ethernet adapters).
- UI copy, glossary & validation: N/A (existing **Find cameras** control label unchanged).
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: keep `netcam_discover.rs` under 1000 lines by placing the multi-interface helper and tests in a sibling module if needed.
