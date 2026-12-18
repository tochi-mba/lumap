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
has said why it will not open, 45 for one that is still starting (a phone on a busy computer
can take half a minute).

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
projector moved, so scan again. *Show it on the wall* plays it again. It never plays in show
mode.

*Try on your wall now* puts an effect over the whole wall to look at: *Snow that settles*, *Trace the
room* or *Bouncing light*. It is not in your show. Press it again to take it off; another one, a new
scan or closing the sheet takes it off too. *Keep it in my show* adds it.

## Put the scan right

The result says where it could not read the wall, as numbered spots. Point at one to see what to do.

| Spot | What happened | What helps |
|---|---|---|
| *Too-bright* | The camera saw pure white. | Less camera exposure or projector brightness, then scan again. |
| *Washed-out* | The room's light was stronger than the projector. | Close the curtains or dim the lights, then scan again. |
| *Blurry* | The finest stripes were too soft to read. | Focus the projector or the camera, or press *Sharpen unsure spots*. |

*Fix it with Claude* asks the [Co-Pilot](../interactive/co-pilot.md) to look at the scan, say what
went wrong and propose changes. It needs an API key, and nothing changes before you say yes.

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
