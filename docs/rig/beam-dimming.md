---
updated: 2026-12-22
related: [several-cameras.md, scan.md, ../ambient/presence.md, ../perform/when-something-fails.md]
---
# When somebody stands in the beam

A second camera can turn a projector's light off where a person stands in it.

The picture lands on whoever walks in front of the projector, light in the eyes included. What
lumap does about it depends on the cameras you have.

## What happens with your cameras

- **No camera.** Nothing. The show plays on, and nothing can tell that anybody is there.
- **One camera**, the one on the **Camera** card. The projector's light is not turned off. With
  **Wake on camera motion** ticked, moving about keeps the ambient scene bright (or wakes it), which
  is more light, not less. A room effect that plays with shadows may draw in or round somebody's
  shadow on the wall; that is decoration, and the light on the person stays.
- **A second camera** whose role is **Second view**. It can watch the beam, as below.

## Turn it on

1. Add the second camera in Rig and give it the role **Second view** ([Several
   cameras](several-cameras.md)).
2. Scan the room. The projector must have been scanned together with that camera.
3. On that camera's card, tick *Beam dimming with* that camera. The first time you tick it, lumap
   asks you to press **I understand** to confirm that this is a comfort and not a safety device. That
   sentence stays on the card.

The card then says what happens to each projector: clear, dimmed, dark, or not protected, and how
much of its picture the camera can watch.

## What it does

The projector turns black where the camera sees somebody in the beam, and stays lit round them.
Anything the window draws over the show (a reveal, a countdown, a notice, a flash) is dimmed by the
same share as the show itself.
The light there comes back about three seconds after nobody is seen, and later each time they turn
out to be there still.

Beam dimming stays on when you start a party with **Party now**, using the same camera and scan map.

When lumap cannot tell who is in the beam, the whole projector goes dark: before the first
judgement, while the scan is still loading, and when the camera stops, freezes, is turned, or is
more than a second behind with its answer. While lumap shows its own test patterns (a scan, a
position check) nothing is dimmed, because the patterns must arrive whole.

## What it does not do

This is a comfort and not a safety device: do not look into the lens.

- It is as late as the camera's picture: somebody who steps into the beam is lit until the camera
  has shown them, half a second or more with a phone's.
- It does not cover what the camera cannot see, or a projector that was never scanned with it.
- It has been tested with made-up pictures only, not yet with people in a real room.

**Blackout** stops all of the projector's light at once, with any cameras or none.
