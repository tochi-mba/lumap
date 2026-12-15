---
id: room-edges-judged-on-the-wall
title: See the room's edges lit on the real wall, and mark which ones were right
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-vision/src/room_features/evidence.rs]
depends: []
added: 2026-12-15
---
The finder is measured on drawn rooms only (docs/plans/one-scan.md, Edges worth lighting). On 23 saved scans it offers 6 edges each, and nobody has checked them against the rooms. Do: scan the real room, press All on in Light on the room's edges, and photograph the wall through the camera. Count the lit edges that are real, the ones that are not, and how far the light misses each end. Done when the counts are in one-scan.md and the limits in evidence.rs (STEP, the six offered) are kept or changed because of them.
