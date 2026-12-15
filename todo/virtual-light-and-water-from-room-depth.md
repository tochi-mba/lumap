---
id: virtual-light-and-water-from-room-depth
title: Two new room effects: a lamp that lights the room's real shapes, and water that rises round them
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/scan/room3d.rs, crates/lumap-vision/src/depth.rs, crates/lumap-session/src/room/light_fx.rs]
depends: []
added: 2026-12-15
---
Split from stereo-camera-poses-from-scan. ScanData::room3d() gives the room in three dimensions from two cameras' scans, without a scale. depth.rs has virtual_light_shade and water_level_mask, tested and not used. Left: RoomEffect variants for both (core project, catalogue tile, room/light_fx.rs) that read room3d(), a lamp position as a share of the picture's width and not metres, the water level along the room's up (the first camera's up is not the room's: use the floor plane or let the user level it), and the plain reason from Room3d::says() on the tile when the depth is not known. Done: a test that the lit side of a box follows the lamp, one that water covers the low parts first, and one that an unknown depth draws nothing and says why.
