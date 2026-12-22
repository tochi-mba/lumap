---
id: a-fine-grid-on-a-flat-wall-stays-straight
title: A fine grid on a flat wall looks straight after a scan, with no waves or steps
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: [rig-a-fine-grid-shows-how-true-the-scan-is]
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes (four scans). Do not look into the projector's lens. The scan flashes
stripes for a minute or two: warn anybody who minds flashing light.

## Setup

- The projector on a plain flat wall, plugged in and set to *Extend* (Windows key and `P`).
- The phone as the camera on a stand, not in a hand. Its screen set to stay on.
- Room lights off, curtains closed.
- A new show, or one you do not mind changing. Save it first if you want it back.

## Steps to try

1. Open **Rig** (key `1`). On the *Camera* card press *Look through it* and aim the phone so the
   projector's whole picture is inside the camera's picture. *See:* the wall in the camera's
   picture, with a little room round the light.
2. Press **Scan the room**, the first button in Rig, and step out of the light. *See:* white,
   black, then stripes on the wall for a minute or two; then the result sheet with the wall on it.
3. On the result sheet press *Close*. Open **Design** (key `2`), tab **Surfaces**, and press
   *Use whole scanned wall*. *See:* one surface that covers what the scan saw.
4. Open the tab **Library**, choose the filter *Set up* and press the **Grid** tile. *See:* a
   grid on the whole projector, pixel for pixel, over the show. Its lines are the projector's
   own straight lines. Now press **Fine grid from the scan**, under it. *See:* thin lines close
   together, drawn through the scan, with nothing written on the wall. Walk up to it and look
   along the lines, also in the corners.
5. Stand back and look along the surface's sides and the grid lines beside them. In **Rig**,
   on the scan's result, press *Play the room on the wall* and look at the glowing edges too.
6. Without moving anything, scan again (step 2) and press *Keep the old places* if lumap asks.
   Compare where the surface's sides land with a photo of the first time.
7. Make the camera a little soft (breathe on the lens, or zoom so it is less sharp) and scan
   once more.

## What good looks like

- The lines of *Fine grid from the scan* look straight, and as far apart everywhere.
- The surface's sides and the glowing edges of the reveal are straight and lie along the
  grid's lines: no slow waves and no small steps every few lines.
- Two scans from the same place put the surface's sides in the same place, within a pixel or
  two of the projector.
- A soft camera gives nearly the same result as a sharp one.

## What a fail looks like, and what to note

- Lines that wave slowly, that step sideways every few lines, or that bend in the corners of
  the camera's picture.
- Sides that land somewhere else on the second scan with nothing moved.
- Note: a photo of the grid from where you stand and one taken close up, which scan it was
  (first, second, soft), the status line at the bottom of lumap's window, and the scan's folder
  (`<show>.scan/<projector>/`). The log of the run is the newest `lumap-<id>.log` in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Scan with a lamp on low: lines should stay straight where the wall still reads.
- Look at the corners of the picture, where the camera is least sharp: no bend should start there.
- Look at a numbered trouble spot on the result sheet: its lines may be less exact, but they
  should not jump.
- Press **Blackout** (`B`) during the stripes: the scan stops and the old scan is kept.
- Touch the phone during the stripes: the line at the foot of the scan sheet should say the
  camera moved.

## Back to normal

- Press `Escape` to take the grid off, then `Ctrl+Z` until the surface is gone, or close the show without saving.
- Wipe the phone's lens. Turn **Blackout** off if it is on.

## Where this stands

- The to-do this sheet named when it was written, `read-the-greys`, is not in `todo/` now; the
  feature is in the app.
- *Fine grid from the scan* (lines 20 projector pixels apart, drawn through the scan's own map)
  is written and has not been seen on a wall. The **Grid** of *Set up* is the projector's own
  grid and is not bent by the scan. To-do: `rig-a-fine-grid-shows-how-true-the-scan-is`.
