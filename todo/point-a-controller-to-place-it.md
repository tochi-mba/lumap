---
id: point-a-controller-to-place-it
title: With no camera, a controller joins the room effects where it points
status: open
priority: 2
area: game
files: [crates/lumap-session/src/room/listening.rs]
depends: []
added: 2026-12-21
---
The owner's idea, 2026-12-21: when no camera can see a controller's light, use its gyro as the pointer does, so Fireflies and the other room effects still know where it is.

A gyro knows how a controller turns, never where it is: working a place out from its motion drifts by metres in seconds. What works is pointing. (1) Point to steer: a lamp with no located place (listening.rs skips it today) stands where its gyro pointer lands on the wall while it is held to aim, so the fireflies follow the beam. (2) Point to place: point at the spot where the controller will stand and press; it is kept as that lamp's place until it is picked up and moved (the gyro does know that) or a camera finds it, and is shown as placed by hand, never as found. A place a camera found always wins. Reuse pad_pointer.rs and its recentre, and say plainly in the lamp's row which of the two it is. The reveal after a scan counts a placed lamp as located.

How a person uses it. The lamp's row says where lumap thinks it is and how it knows: Found by the camera, Placed by you, Following where you point, or Not placed yet, and the last one has a Place it button beside it. That button is also offered where a room effect uses controllers and none is placed. Placing shows a ring on the wall and in the canvas where the controller points, in that lamp's own colour, with one line of what to do (point at the spot, press the trigger); the press gives a rumble tap, the ring locks and the row changes. Recentre is one button and is named in that line, since a gyro drifts. Picking the lamp up says Moved: place it again rather than leaving it wrong. Clear place is in the row's menu; both are one Undo. With no gyro in the controller, or none connected, it says so and offers a drag on the canvas instead. During a show the ring is never drawn on the wall and placing is off, with the reason. Several lamps are placed one after another, each lighting up to show whose turn it is.

## Docs & ADRs to update

docs/ambient/controller-lamps.md and docs/design/room-effects.md.
