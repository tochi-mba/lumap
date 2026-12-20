---
id: relief-and-lens-bend-on-the-rig
title: Grey by depth - boxes and frames stand out by themselves, and the wide phone lens is straightened
status: untested
priority: 2
area: scan
gear: [projector, phone]
session: camera-and-scan
todos: [depth-for-every-reading]
added: 2026-12-20
last_tested: ""
---

## Setup

- The room as it is for a show, with a few things standing off the wall: a box on a shelf, a picture frame, a door frame. One plain white box against a white wall if you have one.
- The phone camera at its widest lens, where the bend is largest.
- A long straight edge across the picture, close to its border: a wall corner, the top of a door frame or a shelf of 2 to 3 m.

## Steps to try

1. Run a full scan of the projector.
2. In the results press **Grey by depth**.
3. Look at the box, the frame and the door: each face should be one even tone, different from the wall.
4. Look at the white box on the white wall in particular.
5. Open the scan's folder and read `scan.toml`: note the lens's `k1`, its error and where it came from.
6. Scan again on another day, or in daylight, and compare `k1`.
7. Map a surface along the long straight edge near the picture's border and check its side against the real edge on the wall.

## What good looks like

- The wall is one even grey; boxes, frames and doors stand out as even tones of their own, by shape, not by colour. The white box on the white wall shows.
- Clear speckles (misreads) are few and sit on shiny, dark or bounced-light places, not across the wall.
- `k1` is about 0.03 (0.026 to 0.035 was measured on one phone) and the same within its error from scan to scan; it is not 0.
- A 3 m corner edge lies within 0.3 px of a straight line from end to end once straightened.

## Edge cases to poke

- A bare flat wall with nothing on it: **Grey by depth** should not be offered (no rule), and the scan still works.
- The phone right beside the projector: the switch may go away (no rule); the scan must still finish.
- Zoom the phone or change its picture size between scans: `k1` should change with it and still straighten the edge.
- A daylight scan: the tones should be noisier but the faces still told apart.
