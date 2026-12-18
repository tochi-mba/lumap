---
updated: 2026-12-15
related: [scan-daylight.md, calibration-studio.md, alignment.md, ../design/picking-surfaces.md]
---
# Scan the room

Let the camera find the wall, the doors and the boxes your projectors light.

**Scan the room** (Rig ▸ *Camera*). Pick the camera, *Look through it* to aim it so
every projector's picture is inside the frame, then *Scan the room*. Each projector in turn
shows white, black and stripe patterns while the others stay black: about twenty seconds each.
Keep the camera still and stay out of the light. Lights on or off, lumap brings every photo to
one exposure before reading the patterns, measures the room's light and adjusts to it, and the scan sheet says what it sees. The result per projector is kept in `<show>.scan/<projector>/`
(`photo.png`, `camera.png`, `white.png`, `black.png`, `cam2proj.png`, `scan.toml`, `room.toml`) and the
projector remembers its folder (`scan = "…"` in the project file).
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

## What it found

When the scan lands, the sheet shows the wall as the projector sees it with
the room's edges glowing on it, the found surfaces drawing themselves in with their names, and
everything standing off the wall shaded by how far it stands off (point at it for the distance
in projector pixels; *Relief* turns the shading off). Beside it: how
much of the projector the camera saw, the surfaces found, how long the scan took. *See them in
Design*, *Use measured blends* and *Close* are where they were.
At the same moment the scanned projectors play it **on the real wall** for a few seconds. This is
the **reveal**: a line of light crosses the wall and leaves the room's edges glowing exactly on the real edges,
then the found outlines draw on, and the show comes back. It is the proof that lumap knows the
room, and an honest check: outlines that sit beside the real edges mean the camera or the
projector moved, so scan again. *Play the room on the wall* plays it again, becoming *Stop playing the room* while it plays. It never plays in show
mode.

Try-out tiles (*Snow that settles*, *Trace the room*, *Bouncing light*) preview on the wall without
changing your show (no undo step). Press the same tile again, pick another, press `Esc`, or leave
the sheet to take it off; *Keep it in my show* adds it in one undo step. While a show is live,
they stay disabled with *Stop the show first*.

## Put the scan right

The result says where it could not read the wall, as numbered spots. Point at one to see what to do.

| Spot | What happened | What helps |
|---|---|---|
| *Too-bright* | The camera saw pure white. | Less camera exposure or projector brightness, then scan again. |
| *Washed-out* | The room's light was stronger than the projector. | Close the curtains or dim the lights, then scan again. |
| *Blurry* | The finest stripes were too soft to read. | Focus the projector or the camera, or press *Sharpen unsure spots*. |

*Fix it with Claude* asks the [Co-Pilot](../interactive/co-pilot.md) to look at the scan, say what
went wrong and propose changes. It needs an API key, and nothing changes before you say yes.

## It looks wrong

Beside the wall line above the canvas (and inside *Check & fine-tune*), **It looks wrong** helps when the wall does not look right and you do not want to guess technical names. It first checks everything that needs no camera (no open projector, blackout, Master at 0, a held wall, missing media files, slow drawing, dead sound, or a scan that did not load) and offers that single sentence with a one-click fix button.

When none of those explains it (or when you choose *Pick what you see*), it shows six small drawings — *Nothing there*, *Slid off*, *Too dark*, *Blurred*, *A bright spot*, and *Frozen* — and runs the matching check, comparing with the live camera view when a camera is on. Each answer gives one plain-English sentence, one primary fix button, and *That did not help* to step to the next most likely cause.

Right-click the picture for the rest:

- *Play the reveal on the wall* shows the found edges on the real wall again.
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
