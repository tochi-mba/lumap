---
id: bump-the-projector-and-put-it-back
title: Bump the projector - two photos put the picture back on the real wall
status: untested
priority: 1
area: scan
gear: [projector, webcam]
session: dark-room-projector
todos: [bumped-put-it-back]
added: 2026-12-20
last_tested: ""
---

## Setup

- A saved show with the projector on Display 2, scanned today (so its scan keeps guard spots), the camera in place and not touched since.
- Three surfaces fitted to real objects: a flat panel, a curved mesh (a Bezier surface on a bowl or a round frame) and a door or a box face, each showing a picture with clear edges.
- Note where each picture's corners sit on its object (a photo from the phone is enough).

## Steps to try

1. Knock the projector lightly: turn it about a degree and slide it a centimetre. Look at the wall.
2. Press **Check position** (or open the go-live sheet). Read the sentence it gives.
3. Press **Put it back** beside the sentence. Watch the wall: the dots, then the dark dots.
4. Press **Undo**, then **Redo**.
5. Zoom the projector a little (2 %) and press **Put it back** on the live screen with no cue running.
6. Stand in front of the wall, covering most of the picture, and press **Put it back**.
7. Turn **Blackout** on and press **Put it back** on the phone remote (a show link). Then press it on a guest link.
8. Leave the projector still, change the room's light (curtains open, a lamp on) and press **Put it back**.
9. Pull the box or a cabinet with a mapped face 30 cm out from the wall and press **Put it back**.

## What good looks like

- Step 2 says the projector moved, and offers **Put it back**.
- Step 3 takes two photos (about four seconds), and every picture lands back on its object, sides within a camera pixel or two; the curved surface stays curved. The message says the projector was bumped and how many surfaces moved.
- Undo puts every surface where the knock left it, as one step; Redo puts them back. After closing and opening the show, **Check position** says the projector is where it was scanned, and nothing moves a second time.
- After the zoom the pictures fit again in one press.
- Standing in the picture: nothing moves, and the message says it could not read enough dots and to step out of the light or scan again.
- Under Blackout the wall stays black and lumap says to lift the blackout first. The guest link is refused.
- With only the light changed: *has not moved: nothing changed*, and nothing moves.
- With the cabinet pulled out: *Something in the room was moved*, naming that surface, and nothing moves.

## Edge cases to poke

- Open a show scanned before this change (no guard spots in its `scan.toml`) and do steps 1 to 3: it should work the same.
- Knock the camera instead of the projector: the message should say the camera was moved, and the surfaces stay.
- Knock the projector hard (a few degrees): it should say to scan again, and change nothing.
- Start a cue running and look at **Put it back** on the live screen: it is greyed out and says to stop the show first.
