---
id: lens-from-two-scans-on-one-spot
title: Two scans from one spot give the camera's focal length
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/stereo_pose.rs,crates/lumap-session/src/scan/room3d.rs]
depends: []
added: 2026-12-15
---
Two scans with the camera turned a little and hardly moved give no depth, but they can give its focal length and lens bend, which NotKnown::SameSpot throws away. Tried while the free projector went into the two-scan solver and left out, because it was wrong and sure of itself: with two unrelated cameras 1 to 15 cm apart and 3 m from the wall, about a third of the fits gave a focal length 20 to 300 percent off, some with a stated error under 3 percent. Starting from a pure turn made it worse. What should help: one shared focal length when both scans came from the same camera, the lens bend held from elsewhere, and giving nothing unless several starts agree. Test: turned 5 degrees and moved 1 percent of the distance gives the focal length within 2 percent over many noise seeds, and a projector moved between the scans is refused.
