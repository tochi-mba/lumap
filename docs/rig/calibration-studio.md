---
updated: 2026-12-22
related: [scan.md, alignment.md]
---
# The Calibration Studio

One window for scanning and for the checks you run after a scan.

## The Calibration Studio

**What it is.** One window for scanning and for the checks you run after a scan. It has two
tabs: *Scan* and *Check & fine-tune*.

**Where.** At the top of Rig: *Check & fine-tune...* beside *Scan the room*, or
right-click the *Camera* card and choose *Open the Calibration Studio*. Before any projector is scanned it
opens on *Scan*; after, on the checklist.

On *Scan*, *Scan the room now* comes first: one click runs the same scan as *Scan the room*.
Under it stands the camera's state (*camera ready*, *starting the camera*, or what is wrong), and,
only when that is so, that no projector is on a display yet. *Turn the camera's picture* unfolds
the buttons that turn it. When the camera has a problem a box says which (*No camera detected*, *Camera feed is frozen*, *Camera is
busy in another app*, *Phone or Wi-Fi camera looks offline*, *Camera could not start*) and offers
*Retry camera*, a camera switch, and *Manual 4-corner pin* to skip the camera and drag corners by
hand.

*Check & fine-tune* needs a scan (without one it says *No room scan yet* and offers *Go to the
scan*). With several scanned projectors, pick one under *Projector:*. The first four take
seconds and change nothing; *Sharpen unsure spots* takes minutes and makes the scan finer:

- *Check projector drift*: a two-second check that each projector is still where it was
  scanned. Use it when the picture slid off its surfaces. If a projector moved it offers
  *Re-align*. If the camera moved it offers *Scan again*, because a re-align needs the camera where
  it stood.
- *Check alignment of all surfaces*: projects every outline and measures each side against the
  real edge. The sheet is described in [Check the alignment](alignment.md).
- *Did it move?*: shows white and black on the chosen projector to confirm it is where the
  scan says. Step out of the light first: it asks all four sides of the picture, and says so when
  something stands in it. It does not run while the wall is blacked out.
- *Check glare*: photographs the wall dark and with the show, and lists bright spots and light
  landing outside your surfaces, each with the surface it is on. *Dim* lowers that surface's
  level by a quarter (never below 10 %); *Mask* cuts the spot out of the surface (or of every
  surface on that projector when the spot is on none). Both are one undo step. A clean result
  reads *Glare check clean on* the projector, with its peak and stray light.
- *Sharpen unsure spots*: the close-up pass over the places the scan read badly.

Under the checklist, *See them in Design* goes to Design with the found surfaces, *Show it on the
wall* replays the reveal, and *Close* closes the window.

**What can go wrong.** The checks use the projector windows and the camera: with the camera
turned off (*Turn the camera off* on the card) or no picture, they cannot run. Glare results name
the kind of spot in a technical form (for example `glare_hotspot`); the surface name and the peak
are what matter.
