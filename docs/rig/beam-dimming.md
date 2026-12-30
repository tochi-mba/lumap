---
updated: 2026-12-30
related: [several-cameras.md, scan.md, ../ambient/presence.md, ../perform/when-something-fails.md]
---
# When somebody stands in the beam

Any scanned camera can turn a projector's light off where a person stands in it.

**Warning:** this is comfort dimming, not an eye-safety device. Do not look into the projector
lens, and press **Blackout** (`B`) to cut all light immediately.

The picture lands on whoever walks in front of the projector, light in the eyes included. What
lumap does about it depends on the cameras you have.

## What happens with your cameras

- **No camera.** If the show defines *People walk here* areas (`walk_areas`), those output polygons
  are capped at 40 % light with no camera at all (skipped only during scan/calibration test
  patterns, and always beaten by **Blackout**). Otherwise the show plays on and nothing can tell
  that anybody is there.
- **One camera**, the one on the **Camera** card. Once scanned, it can watch and dim the beam too.
  Its card reminds you that *to the side is better* (beside the projector a body hides its own
  shadow) and that while the main camera is busy with a scan or check, the wall dims safely. With
  **Wake on camera motion** ticked, moving about keeps the ambient scene bright (or wakes it), which
  is more light, not less. A room effect that plays with shadows may draw in or round somebody's
  shadow on the wall; that is decoration, and the light on the person stays.
- **Any scanned camera** whose role is **Main**, **Second view**, or **Audience view**. It can watch
  the beam, as below. When two cameras watch the same projector, the darker answer always wins.

## Turn it on

1. Add a camera in Rig (the **Main** camera, a **Second view**, or an **Audience view**; see
   [Several cameras](several-cameras.md)).
2. Scan the room. The projector must have been scanned together with that camera.
3. On that camera's card, tick *Beam dimming with* that camera. The first time you tick it, lumap
   asks you to press **I understand** to confirm that this is a comfort and not a safety device. That
   sentence stays on the card.

The card then says what happens to each projector: clear, dimmed, dark, or not protected, how much
of its picture the camera can watch, how well that camera's delay lets it protect people, and (when
measured) the measured delay in milliseconds (`Measured delay: X ms.`).
While beam dimming is on for any scanned camera (Main, Second view, or Audience view), the host's
*Full remote* phone page also shows one read-only status line: *Dimming on people: on*, or
*Dimming on people: camera lost* when any watching camera stopped, was turned, or has not sent a
picture yet. Scoped phone links (Show, Room, Guest, Game) never see this line.

## What it does

The projector turns black where the camera sees somebody in the beam, and stays lit round them.
Anything the window draws over the show (a reveal, a countdown, a notice, a flash) is dimmed by the
same share as the show itself.
The edge around a person widens with the camera's delay at walking pace (1.4 m/s), using
`5 cm + speed * (lag + one picture + 50 ms) * D/(D-z)` (with `D/(D-z)` = 1.5 and picture width =
2.5 m when unknown), and is never narrower than 3 raster pixels.

How lumap dims depends on the camera's measured delay (never a manual choice):

- **Under 0.25 s:** the shaped dark patch follows people. Card note: *Light stays off people. Quick
  turns may still catch some.*
- **0.25 s to 1.0 s:** the shaped dark patch holds for somebody standing still, and the whole
  picture drops to 30 % while anybody moves (the dark patch stays dark). Card note: *This camera is
  X.X s behind: people walking are lit for a moment.*
- **Over 1.0 s (or unmeasured):** the whole picture drops to 30 % while anybody is in the beam (the
  dark patch stays dark). Card note: *This camera is X.X s behind. It can dim the picture after you
  stepped in, not before. A webcam would be quicker.*

Darkness comes at once. Light rises back from dark to full in no less than 0.5 s on the frame clock
(at most a fifth of full per frame), so a returning camera picture never flashes bright. While
somebody was seen in the last 10 s, the show's own jump to white is slowed by the same 0.5 s limit.
A detection that flickers on and off keeps the light held off, so no place switches sharply between
light and dark more than three times a second.

The light where somebody was seen stays off for about three seconds, then tries returning at no
more than 20 % light (waiting for the camera's measured delay plus slack and a short settle time,
never jumping past 20 % or lifting a darker 10 % / 0 % level). If their shadow shows again, or if
the camera still cannot confirm the wall is empty once the wait ends, the patch drops straight back
to dark and waits longer each time (3, 6, 12, 24, then 30 s). Somebody standing still is never
flashed with full light. Once the camera clearly sees the empty wall at 20 %, light climbs smoothly
back to full. If the camera is lost while a patch is being probed, that patch stays dark until the
probe wait ends.

If one connected shadow covers more than 45 % of the watched picture (somebody right at the lens,
or a room light switched on), the whole picture drops to 10 % at once and the shadow stays dark.

Where the camera cannot tell whether somebody is there (out of the camera's view, too dark for a
shadow to show, or a show that changes fast), that place is held at 30 % instead of full light. On a
weak projector (white less than 120 levels over black), 30 % is not bright enough for the camera to
clear automatically, and the card says so. Above 30 %, light climbs smoothly slow enough to stay
under the camera's change threshold within each camera window (about 7 s for a measured delay, 15 s
when unmeasured), so an empty steady room reaches full light and stays there without dropping back
to 30 %; if an unsure region is ever brighter than 30 %, it drops back to 30 % rather than staying
held bright.

Beam dimming stays on for **Main**, **Second view**, and **Audience view** cameras when you start
a party with **Party now**, using the same camera and scan map, and **People walk here** areas stay
capped at 40 % during the party too.

Before the first judgement ever and while a scan is still loading, the projector stays dark (0 %).
Once a camera has judged a scan, if that camera is lost (stopped, frozen, held off, turned since its
scan, or more than a second behind with its answer), the wall drops to 30 % while every place where
somebody stood stays dark until its hold wait runs out, and the card says: *The camera stopped, so
lumap cannot see people. The picture is dimmed to be gentle. Fix the camera or turn dimming off.*
The card offers **Retry camera** and **Turn dimming off** right under that message.
While lumap shows its own test patterns (a scan, a position check) nothing is dimmed, because the
patterns must arrive whole.

## What it does not do

This is a comfort and not a safety device: do not look into the lens.

- It is as late as the camera's picture: somebody who steps into the beam is lit until the camera
  has shown them, half a second or more with a phone's.
- It does not cover what the camera cannot see (those places stay at 30 %), or a projector that was
  never scanned with it.

**Blackout** stops all of the projector's light at once, with any cameras or none.
