---
id: creature-the-moth-you-never-see
title: New creature: The Moth You Never See, only its shadow circles the lamp
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: []
added: 2026-12-15
---
Pitch: The big soft shadow of a moth circles your lamp, and there is no moth.

The moment: People look for it between the lamp and the wall. Then you pull the controller's
trigger, its light comes on across the room, and after the time a flight would take, the shadow is
circling there instead.

How it works: The lamp's glow on the wall is projected (leave the real lamp off): a warm pool
fading with distance. The moth is a point moving in front of the wall, and only its shadow is
drawn, with the true sums: near the bulb the shadow is huge, soft and fast, near the wall small,
sharp and slow. Two shaped wings fold with each flap. Sometimes it lands on the lampshade itself,
a tiny dark shape walking on the lit shade. Wingbeats quicken with the music. A hand in the light
sends it up. When the controller is the brighter lamp it leaves, crosses the dark unseen, and
arrives; the first pool dims once it has gone. By midnight it rests on the wall with its wings
flat. No scan is needed, only a click on the lamp. With no controller it stays with one lamp.

Settings: Lamp, a pin (`lamp`). Moths, 1 to 5 (1). Glow, 0.1 to 0.6 frame widths (0.3).
Restlessness, 0 to 1 (0.5).

Built from: `Pin`, `controller_pos` and `trigger_held` in `room/signals.rs`,
`room_fx/light_kit.rs` for warm light, the lamp surface's outline for the shade.

Hard part: a shadow crossing a small pool can act like a flicker. Cap the shadow at a third of the
pool and the crossings at under three a second.

Walking away: a shadow on a wall is right from everywhere.

Done when: a test holds the shadow's size and softness to the geometry at five distances; the
light lost to the shadow never passes a third of the pool; somebody waves a hand to shoo it.

Size: small. Wow: 5.
