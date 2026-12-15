---
id: depth-glass-ball
title: New 3D piece: Glass Ball, it rolls along your shelf with your room inside it
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/physics/balls.rs, crates/lumap-session/src/room/solids.rs, crates/lumap-core/src/rules/shake.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [ledges-that-lean]
added: 2026-12-15
---
Pitch: A big glass ball rolls along your real shelf, and inside it is your own room, bent and
upside down.

The moment: You lean in and find your own poster, the wrong way up, sliding round in the glass.
Then it drops off the end of the shelf, bounces on the one below, and you tilt the controller to
roll it back.

How it works: Inside the disc, 60 to 110 pixels in radius, each point looks up the scan photo at
the opposite side of the ball, with more bend toward the rim, so the whole room is in there, lit,
while the real one is dark. Add a thin bright rim, a highlight on the lamp's side, and the thing
that sells it: a shadow on the wall with a hot bright spot in its middle, as real glass throws. A
few bubbles inside turn with the roll. Ledges carry it, ledge ends drop it, and the room leans
slowly from side to side so it never just leaves. It goes out of sight only behind cover and comes
out the other side in its own time. Beats tap it along. A hand stops it. With no scan there is no
photo to bend, so it bends the content of the surface behind it and rolls along that surface's
lower edge.

Settings: Radius, 40 to 140 pixels (85). Lean, how far the room tips, 0 to 1 (0.4). Glass, clear,
amber or smoke (clear). Tilt with the controller, on or off (on).

Built from: `ScanData::photo`, `crates/lumap-vision/src/physics/balls.rs` with the solids from
`crates/lumap-session/src/room/solids.rs`, the controller's accelerometer (already read for
`crates/lumap-core/src/rules/shake.rs`).

Hard part: a white room gives a white ball. Lift the photo's contrast and colour, and bend hard
enough that the door frame, the poster and the lamp are always in view.

Walking away: it touches the wall and stands 8 to 12 cm out, so its outline holds to about 25 to
35 degrees. What you see in the glass should change as you move and does not, and nobody can tell.

Done when: a test sends a known photo through the ball and finds it inverted; the ball never
leaves the solids; from 3 m a person can name something of theirs inside it.

Size: medium. Wow: 5.
