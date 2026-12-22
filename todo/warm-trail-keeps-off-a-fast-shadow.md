---
id: warm-trail-keeps-off-a-fast-shadow
title: Warm trail keeps as far off as a shadow can really move, not only a slow walk beside the wall
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/warm_trail.rs, crates/lumap-vision/src/warm_trail_tests.rs]
depends: []
added: 2026-12-22
---
Found in the second reading of `room-slow-magic` (2026-12-22). Light where people are: built, tested and read by a second agent before it lands; it must be done before anything calls `WarmTrail`.

`WALK` in warm_trail.rs is 0.8 of the picture's shorter side a second: 1.2 m/s in front of a picture 1.5 m high. Three things make the real shadow faster:

- **The shadow outruns the person.** Somebody at distance z from the wall, with the projector at D, throws a shadow that moves D/(D-z) times as fast. `beam-patch-as-wide-as-the-camera-is-late` takes 1.5 when it is not known, and 1.4 m/s for walking. Together, on a picture 1.4 m high, that is 1.5 a second, nearly twice `WALK`.
- **The shorter side is the width of an upright picture**, so there the height assumed is wrong and the distance too small.
- **Children run**, at 3 m/s and more.

Worked out in a script with the test's own drawn person: somebody who turns back at 1.5 a second is lit for 12, 17 and 16 pictures of 30 a second with the camera 0.2, 0.6 and 1 s late; at 3 m/s with the same factor for 13, 19 and 25. At 2 s nothing glows while anybody is there, so nobody is lit. The distance also leaves out one picture's interval and the way from the drawing to the wall (about 50 ms).

Wanted: the distance from the same numbers as beam dimming, the picture's size on the wall when it is known and the worse case when not, the picture's interval in it. Say in the notes whether running is covered. The price is that the trail shows only behind people who are far off; do not shrink the distance to win that back.

Done looks like: `somebody_who_turns_back_is_never_lit_however_late_the_camera_is` also runs with a shadow at 1.5 of the shorter side a second, and with an upright picture, and nobody is lit.

## Docs & ADRs to update

- None until a person can reach the effect.
- ADR: none expected.
