---
id: sharper-depth-steps
title: Depth steps marked one spot wide, not four
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/depth.rs]
depends: []
added: 2026-12-08
---
depth::steps marks the two spots between each compared pair, so every real step is marked about four spots (24 camera pixels) wide. Room views only trust Steps to confirm cells that are out of shape for this reason, and Steps::along over-counts near steps. Mark only the spot where the disagreement peaks along each comparison line. Done: the depth tests and room_view tests pass with a narrower band; Steps::picture shows thin lines on the room-view golden scan.
