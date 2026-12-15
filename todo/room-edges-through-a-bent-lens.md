---
id: room-edges-through-a-bent-lens
title: Straighten edges for a wide lens before a line is fitted to them
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/room_features/segments.rs, crates/lumap-vision/src/room_features/evidence.rs]
depends: []
added: 2026-12-15
---
A phone's lens bends a long shelf by up to 25 camera pixels in the corner of the picture, so the finder may break it into two edges or miss an end. The scan knows the lens (ScanInfo.lens) and the wall fit already uses it. Do: take the pixels of a segment through the lens before lines are fitted and merged. Done when a drawn room (testroom.rs) seen through a lens with k1 0.03 gives the same edges with the same end errors as without.
