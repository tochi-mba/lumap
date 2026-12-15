---
id: depth-checked-against-the-photo-edges
title: Depth from two scans is checked against the photo's straight edges
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/stereo_pose.rs,crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---
The two-scan solver judges itself by how sure the fit is and by every point lying in front of both cameras. A check from outside is missing: the direction of each face against the straight edges the photo shows on it, refused when they are over 3 degrees apart. It needs the photo's long lines, which face each lies on, and the upright and level directions they share. Until then a wrong answer the fit is sure of would not be noticed.
