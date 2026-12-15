---
id: room-somebody-lives-in-the-wall
title: New room effect: Somebody lives in the wall, a lamp moves about behind the real cracks
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---
Pitch: Warm light leaks from the cracks of your real room, round the door, under the shelf, beside
the switch, and it moves, as if somebody with a lamp were walking about behind the wall.

The moment: The light under the door has two dark gaps in it. Feet. They stop.

How it works: An unseen lamp wanders behind the wall between a few places. Each crack is lit by
how near the lamp is, in a band 3 to 8 px wide on one side of a real edge, fading outward. Two
leg-shaped blockers between lamp and crack make the gaps, which slide as they walk. Habits: it
walks, sits down and reads (one steady crack), drops something, comes up to a crack to look, goes
to bed at the hour you set. Very little light, all on real edges, right from every seat. People:
when the room gets busy the lamp goes out, and comes back after 40 quiet seconds. Going out 1.5 s
late reads as somebody who heard you. No camera: it hides now and then anyway. No music needed. No
scan: the outlines of the mapped surfaces are the cracks.

Settings: How shy (0 to 1, default 0.6); brightness (0 to 1, default 0.5); lamp colour (default
candle); bedtime (off, or an hour, default 23).

Built from: `RoomFields::edge_dt`, `edge_grad`, `steps_proj`; `RoomMotion` in
`crates/lumap-session/src/vision.rs`; panned footsteps later through
`crates/lumap-sources/src/ambient_sound.rs`.

Hard part: With every edge glowing it is just Trace the room. Only long edges and depth steps
count as cracks, and at most a quarter of them are lit at once. The lamp's own movement also
counts as motion to the camera, so measure only where the projector throws no light.

Done when: Less than 6 % of the frame is ever lit and the lit place never jumps (tests). On the
wall somebody opens the real door to look.

Size: small. Wow: 5.
