---
id: room-night-train
title: New room effect: Night train, station lights sweep the wall and bend round the wardrobe
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/soundscape.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [room-shadows-on-strike]
added: 2026-12-15
---
Pitch: The room is a railway carriage at night: the lights of passing stations sweep over the
wall, bend round the wardrobe and throw its shadow ahead of them.

The moment: The long slow row of station windows as it brakes. People sway.

How it works: Window-shaped patches of soft light cross the frame. Each is brighter on the sides
of things that face it, and throws their shadows, with the lamp from Shadows on strike. A journey
is a list: dark country with one farm light, lamp posts, a bridge, a tunnel with orange ticks, a
station where it slows down and stops. The second thing: the station clock shows the real time.
Two more journeys share it: a lift (bands of light go down past you, then the real door's outline
glows) and a lighthouse. Music: posts pass on the beat. No people needed. No scan: the patches
cross a flat wall.

Settings: Journey (train, lift, lighthouse); speed (0.3 to 2, default 1); how much dark between (0
to 1, default 0.5); sound of the rails (off).

Built from: the lamp of Shadows on strike, `RoomFields::relief_grad`, a rails loop in
`crates/lumap-sources/src/soundscape.rs`.

Hard part: Flashing and queasiness. At most two patches a second, each rising over at least 150
ms, never more than a third of the frame lit, and all of them fading in and out 40 px from the
frame's edge.

Done when: A test over ten minutes of journey never breaks those limits, and a shadow always falls
on the far side of the passing light.

Size: medium (small once Shadows on strike exists). Wow: 4.
