---
updated: 2026-12-21
related: [scan-daylight.md, calibration-studio.md, alignment.md, ../design/picking-surfaces.md]
---
# Scan the room

Let the camera find the wall, the doors and the boxes your projectors light.

**Scan the room** (Rig ▸ *Camera*). Pick the camera, *Look through it* to aim it so
every projector's picture is inside the frame, then *Scan the room*. Each projector in turn
shows white, black and stripe patterns while the others stay black: about twenty seconds each.
Keep the camera still and stay out of the light. Lights on or off, lumap brings every photo to
one exposure before reading the patterns, measures the room's light and adjusts to it, and the scan sheet says what it sees. The result per projector is kept in `<show>.scan/<projector>/`
(`photo.png`, `camera.png`, `white.png`, `black.png`, `cam2proj.png`, `sharp.png`, `direct.png`,
`glow.png`, `scan.toml`, `room.toml`), or, when that folder is already there, in a new
`<show>.scan/<projector>.take-...` beside it, and the
projector remembers its folder (`scan = "…"` in the project file). The folder is named after the
projector, so a projector whose name is not only letters, digits, `-` and `_` (or is a name
Windows keeps, such as `CON`) gets none: a show with one still opens and says so, and the
projector is scanned once it is renamed. A scan folder whose white or black picture is not the
size of its map (the files of two scans mixed) is not loaded, and the status says which picture
differs; a colour photo (`camera.png`) of another size is only set aside, and the scan loads
shown by its white picture. If the camera changes its picture size during a scan, that
projector's scan stops and says so, and its previous scan is kept. Blackout keeps the stripes off
the wall, so pressing it during a scan stops the scan, and the previous calibration is unchanged. At its end the scan also picks
about two dozen well-read, matte places on the wall and keeps them in `scan.toml`: after a bump,
*Put it back* shows dots on them and puts the picture back from two photos (see
[Check the alignment](alignment.md#when-the-projector-is-bumped)).
Beside *Scan the room*, *Check & fine-tune...* opens the Calibration Studio on its checklist
(before any scan, on the camera check and Quick Scan): *Check projector drift*, *Check
alignment of all surfaces*, *Did it move?*, *Check glare* and *Sharpen unsure spots*, each with a line on
when to use it. A connected controller gets one row wherever it is shown (this card, the scan
results, the controller card, the Light Bridge): *Located*, *Not located yet* or *Controller
off*, and one *Locate controller* button. With lamps in the room the row is about all of them, and
the button looks for one after another: see [Controllers](controllers.md#locate-controller). Making your
own Unity or Godot game for the room: see [The game kit](../developers/game-kit.md).
*Check alignment* runs a two-second check per projector. A scan started before the camera is
ready waits for it and says why if the camera never starts: twenty seconds for a camera that
has said why it will not open, 45 for one that is still starting (a phone or Wi-Fi camera on a busy network
can take a moment). If a Wi-Fi camera does not answer in Pre-Flight, check that the camera is
powered on and on the same network, or open **Wi-Fi cameras** in the Studio to probe it.

## Aiming the camera

If the first two photos show a view that would spoil the scan (the
projection runs off the picture, is tiny, or cannot be seen) the scan stops before the stripes
and the sheet becomes an aiming aid. The projector stays white; the projection's outline
follows the camera as you move it, a bar and an arrow mark each side it runs off, and a dashed
frame shows how much of the picture to fill. When the view has looked right for a second and a
half the scan checks again by itself (once per projector; after that, *Check again*). *Scan
anyway* scans with the view as it is.

## Review surface positions

After moving the projector, scan the room again. If the new scan can be matched to the old one,
lumap lists the proposed moves for each projector. Compare the yellow outlines in the two camera
pictures. For two similar doors, for example, check the handle and the nearby wall before choosing
*Yes, move it*. Choose *No, keep it dark* if this is a different door.

*Use new places* moves the surfaces and keeps your edits, names and content. Missing surfaces
stay in the project with their visibility off. New faces are available in the scan results.
*Keep the old places* saves the scan without moving any surfaces. Undo reverses the adoption
and the surface changes together, and brings the old scan back whole. *Keep the old scan* puts the new scan away: the show, its
surfaces and its scan folder stay exactly as they were (see
[When a new scan replaces the old one](scan-details.md#when-a-new-scan-replaces-the-old-one)).

## What it found

When the scan lands, the sheet shows the wall as the projector sees it with
the room's edges glowing on it, the found surfaces drawing themselves in with their names, and
everything standing off the wall shaded by how far it stands off (point at it for the distance
in projector pixels; *Relief* turns the shading off). Beside it: how
much of the projector the camera saw, the surfaces found, how long the scan took. *See them in
Design*, *Use measured blends* and *Close* are where they were.

### The reveal

At the same moment the scanned projectors play what the scan found **on the real wall**, for about
nine seconds. This is the **reveal**:

1. The wall goes dark and one point of light wakes. With a controller located in the picture, it
   wakes there.
2. A pulse spreads from it through the room. It reaches what stands out from the wall first and
   goes round it, and every real edge lights up as the pulse passes.
3. Each surface the scan found locks on in turn, nearest first: light runs to it along the real
   edges, brackets land on its corners, and lines that follow its depth fill it. A count on the wall
   goes up with each one, and the largest surfaces show the names you gave them. With no surface
   found, the longest edges take that part. Meanwhile planes of light cross the room and bend over
   what stands in it.
4. The whole room comes alive at once, from your lamps outward, and melts into your show or your
   ambient scene.

**Your lamps play too.** Each controller you use as a lamp stays dark until the pulse reaches the
place where it was located. It flares white, taps once, takes the colour of the pulse there, and goes
off with the wall at the end. One that was never located joins in for the flash. Afterwards every
lamp has the light it had before.

The reveal is also an honest check: lines that sit beside the real edges mean the camera or the
projector moved, so scan again.

**To skip it**, press any key, click anywhere, or go live: the wall and the lamps are yours at
once. *Play the room on the wall* plays it (*Play it again* once it has played), and becomes *Stop
playing the room* while it plays. The picture on the sheet shows the same frames as the wall. It
never plays in a show or a blackout, and with *Reduce motion* on it plays calmly, with no flash.
With the room's sounds on, each surface locks on with a soft tick.

Try-out tiles (*Snow that settles*, *Trace the room*, *Bouncing light*) preview on the wall without
changing your show (no undo step). Press the same tile again, pick another, press `Esc`, or leave
the sheet to take it off; *Keep it in my show* adds it in one undo step. While a show is live,
they stay disabled with *Stop the show first*.

## One more look, only when it helps

At the end of a scan, lumap checks whether one extra photo from another spot is worth taking:

1. If one flat plane explains at least 95 % of the readings within noise and neither shadow nor glare
   covers more than 2 % of the picture, it says *One look was enough: this wall is flat.*
2. If every found surface corner is already known within 1 camera pixel, it says *One look was enough.*
3. Otherwise it says nothing. Asking for one extra photo from a better spot, and taking it, is
   planned.

## Put the scan right

The result says where it could not read the wall, as numbered spots. Point at one to see what to do.

| Spot | What happened | What helps |
|---|---|---|
| *Too-bright* | The camera saw pure white. | Less camera exposure or projector brightness, then scan again. |
| *Washed-out* | The room's light was stronger than the projector. | Close the curtains or dim the lights, then scan again. |
| *Blurry* | The finest stripes were too soft to read. | Focus the projector or the camera, or press *Sharpen unsure spots*. |
| *lit by bounced light* | Light bounced off a bright wall or object nearby and flipped wide stripes. | Aim the projector more straight on, cover the reflecting wall, or scan that area again on its own. |

*Fix it with Claude* asks the [Co-Pilot](../interactive/co-pilot.md) to look at the scan, say what
went wrong and propose changes. It needs an API key, and nothing changes before you say yes.

## It looks wrong

Beside the wall line above the canvas (and inside *Check & fine-tune*), **It looks wrong** helps when the wall does not look right and you do not want to guess technical names. It first checks everything that needs no camera (no open projector, blackout, Master at 0, a held wall, missing media files, slow drawing, dead sound, or a scan that did not load) and offers that single sentence with a one-click fix button.

When none of those explains it (or when you choose *Pick what you see*), it shows six small drawings (*Nothing there*, *Slid off*, *Too dark*, *Blurred*, *A bright spot*, and *Frozen*) and runs the matching check, comparing with the live camera view when a camera is on. Each answer gives one plain-English sentence, one primary fix button, and *That did not help* to step to the next most likely cause.

Right-click the picture for the rest:

- *Play the room on the wall* plays the reveal (*Play it again* once it has played).
- *Try an effect on the wall* starts snow, a light that traces the room, or a bouncing light.
- *Fix the scan with Claude* is the same as the button.
- *Shade the relief* and *Show the trouble spots* switch the shading and the numbered spots on the
  picture.

## One model of the room

Each projector's scan folder keeps `room.toml` alongside `scan.toml` (and copies it when you save a
room spot). It holds the fitted wall and object planes (`[[plane]]`), detected edge lines
(`[[line]]`) with how much of each line was backed by real points and which photos saw it, line
crossings (`[[corner]]`), faces (`[[face]]`) pointing to closed loops of lines with parent/child
links such as panels on a door, solver checks (`[[rule]]`), and your manual adjustments
(`[[edit]]`).

Keeping names, parent links, and edits in `room.toml` lets a saved scan reopen with the same
surfaces and names, and lets screens explain inferred boundaries (such as `"I worked this side out
from the other three"` when three sides were seen and the fourth was derived). If `room.toml` is
missing, damaged, or written by a newer version, lumap rebuilds the model cleanly from the scan's
photos, replays saved edits when compatible, and notes `"remade from the photos"`.

## Wall directions for squaring

When you choose *Fit to scan ▸ Square to the object* or *Make level* on a four-corner surface,
lumap reads the room's upright edges from the full-size photo (straightened for lens bend) to find
one vertical *up* direction for the room, then finds each face's horizontal *level* direction from at
least three non-upright edges on that face (or edges totaling at least a quarter of its width)
within three degrees of square to *up*. Squaring then happens on the wall's own plane rather than
in the camera's perspective; *Square as I see it* stays available in the same menu when you want a
surface rectangular from the camera's viewpoint instead. If a face has too few straight edges,
lumap falls back cleanly to camera-view squaring.

## Checking each stripe pair as it runs

After each stripe pair is photographed, lumap checks on a small thumbnail that the pattern plus
its inverse still equals the white plus black baseline after adjusting for exposure
(`e(x) = (P/g + Q/h) / S - 1`). When at least 2 % of the lit view is off by 15 % or more, lumap
names the cause and acts right away instead of waiting for the decode:

- **A late camera frame** (collapsed contrast or residual shaped like the previous pattern):
  repeats the pair and waits longer for later patterns.
- **The camera moved** (errors of both signs along strong edges): measures the shift in camera
  pixels. Under 1 px carries on; from 1 to 4 px corrects the later photos and repeats the pair;
  over 4 px starts the stripes over from white and black.
- **The room's light changed** (smooth residual growing over several pairs or a large instant
  shift): photographs black and white again in place and keeps the baseline snapshot nearest in
  time.
- **Something moved in the light** (a compact blob): repeats the pair.

Each pair is repeated at most twice, and a projector scan repeats at most eight pairs in all.
Any pair still off after its repeats is recorded as suspect for the next stage. If over a third
of checked pairs fail (after at least six pairs), lumap turns the check off for that scan, logs
it, and finishes as usual. At the end of the projector's stripes, closing black and white photos
are compared with the opening pair in the same way.

While photos are being taken again, the line at the foot of the scan sheet says why and what to
do, for example *Taking photos again: something moved in the light. Stay out of the light until
the scan is done.* The rung of a pair taken twice names what spoiled its first try.
