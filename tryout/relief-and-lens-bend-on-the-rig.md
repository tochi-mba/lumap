---
id: relief-and-lens-bend-on-the-rig
title: Grey by depth - boxes and frames stand out by themselves, and the wide phone lens is straightened
status: untested
priority: 2
area: scan
gear: [projector, phone]
session: camera-and-scan
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 25 minutes, and a second scan on another day. Do not look into the projector's
lens. The scan flashes stripes.

## Setup

- The room as it is for a show, with a few things standing off the wall: a box on a shelf, a
  picture frame, a door frame. One plain white box against a white wall if you have one.
- The phone as the camera at its widest lens, on a stand. Room lights off.
- A long straight edge across the picture, close to its border: a wall corner, the top of a door
  frame or a shelf of 2 to 3 m.
- A saved show. A text editor (Notepad) to read one file.

## Steps to try

1. Open **Rig**, aim the camera with *Look through it*, and press **Scan the room**. Stay out
   of the light. *See:* the result sheet with the wall on it.
2. On the result sheet press **Grey by depth**. *See:* the photo turns to greys: the main wall
   one tone, things that stand off it other tones.
3. Look at the box, the frame and the door: each face should be one even tone, different from
   the wall. Look at the white box on the white wall in particular.
4. Save the show. Open the folder `<show>.scan`, the projector's folder in it, and `scan.toml`
   in Notepad. Find the lens's `k1`, its error and where it came from. Write them down.
5. Scan again on another day, or in daylight, and compare `k1`.
6. In **Design** make a surface along the long straight edge near the picture's border, and
   check its side against the real edge on the wall.

## What good looks like

- The wall is one even grey; boxes, frames and doors stand out as even tones of their own, by
  shape and not by colour. The white box on the white wall shows.
- Speckles (misreads) are few and sit on shiny, dark or bounced-light places, not across the wall.
- `k1` is about 0.03 (0.026 to 0.035 was measured on one phone), the same within its error from
  scan to scan, and not 0.
- A 3 m corner edge lies on the surface's straight side from end to end.

## What a fail looks like, and what to note

- A wall that shades from light to dark with nothing on it, or a box that does not show.
- `k1` that is 0, or jumps from scan to scan by more than its error.
- A straight surface side that leaves the real edge in the middle and meets it at the ends
  (the bend was not taken out).
- Note: a screenshot of **Grey by depth**, the `k1` line of `scan.toml` from each scan, the
  phone and the lens you used, a photo of the surface on the edge, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A bare flat wall with nothing on it: **Grey by depth** should not be offered, and the scan
  still works.
- The phone right beside the projector: the switch may go away; the scan must still finish.
- Zoom the phone or change its picture size between scans: `k1` should change with it and still
  straighten the edge.
- A daylight scan: the tones should be noisier but the faces still told apart.

## Back to normal

- Press **Grey by depth** again to turn it off, and *Close*. Delete the test surface (`Ctrl+Z`).
  Put the phone back on its usual lens.

## Where this stands

- The to-do this sheet named when it was written, `depth-for-every-reading`, is not in `todo/`
  now; the feature is in the app. Open to-dos near it: `depth-from-one-scan`,
  `depth-checked-against-the-photo-edges`.
