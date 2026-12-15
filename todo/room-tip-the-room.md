---
id: room-tip-the-room
title: New room effect: Tip the room, grains of light pour off your shelves when you tilt the controller
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/solids.rs, crates/lumap-sources/src/live_input/gamepad/mod.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [ledges-that-lean]
added: 2026-12-15
---
Pitch: A few thousand grains of light lie on your shelves and door frames; tilt the controller and
the room tips, the sand pours off sideways, and the side of the door becomes the floor.

The moment: Turning the pad upside down.

How it works: A falling-sand grid, 320 x 180 cells, about 6,000 grains, with gravity in any
direction. Real edges are solid. Resting grains glow dim and warm, moving ones bright. Sand that
reaches the frame's edge falls out and trickles back in over the highest ledge, so the projector's
rectangle never fills up and shows itself. Gravity comes from the pad's motion sensor; with no
such pad the room tips a quarter turn by itself every 40 s, on a bar when music plays. With a
camera the room can lean towards the side where most people are, over 4 s: the crowd is the
ballast, and the 1.5 s vanish inside the lean. No scan: three shelves of its own.

Settings: What tips it (controller, by itself, people); how much sand (0 to 1, default 0.5); grain
(1 to 3 px, default 2); colour.

Built from: `structure` and `seal` in `crates/lumap-session/src/room/solids.rs`,
`GamepadState::accel` in `crates/lumap-sources/src/live_input/gamepad/mod.rs`, one new field in
`LiveSignals`, filled in `Runtime::listen`.

Hard part: Sand finds every gap in a broken edge. Seal the solids and close gaps up to 4 px along
each line; the leaning ledges do the rest.

Done when: The number of grains never changes, gravity to the right piles sand against upright
edges, and a step takes under 4 ms (tests).

Size: medium. Wow: 5.
