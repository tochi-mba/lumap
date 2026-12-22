---
id: small-doors-have-limits
title: A silent client cannot hold the depth bridge, and a companion picture is opened with limits
status: open
priority: 3
area: security
files: [crates/lumap-sources/src/live_input/depth_bridge.rs, crates/lumap-sources/src/local_path.rs]
depends: []
added: 2026-12-22
---
Split from osc-on-the-network-asks-who (audit 2026-12-22), checked by reading, not run. A client that connects to the depth bridge and sends nothing keeps it for itself: read_tcp_client goes on waiting and run_tcp accepts nobody else. open_image in local_path.rs calls image::open without size limits, so a picture a shared show names can ask for a great deal of memory. Done: a client silent for some seconds is let go, and open_image uses the limits the other image path has; a test for each. The first half is the same function as `kinect-bridge-socket-blocks-on-windows`: do them together, and drop it if the Kinect is not built.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice, and the page that describes it.
