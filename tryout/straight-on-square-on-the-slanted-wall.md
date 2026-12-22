---
id: straight-on-square-on-the-slanted-wall
title: Square to the object - a projected square on the most slanted face measures square by tape
status: untested
priority: 2
area: scan
gear: [projector, webcam]
session: camera-and-scan
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes. You stand at the wall with a tape: do not turn to face the projector.

## Setup

- A scanned room where the camera sees one face at a steep angle (40 degrees or more), with real
  straight edges on it: a door frame, shelf edges, skirting or a picture frame.
- The projector's window open on the wall (the output pill at the top right, *Show on wall*).
- A tape measure, a little masking tape, and a spirit level if you have one.

## Steps to try

1. In **Design**, tab **Surfaces**, press *+ surface* and drag its corners onto the most slanted
   face. In the **Library**, filter *Light*, press *White*. *See:* a white
   four-sided patch on that face.
2. Select the surface. In the inspector on the right open the *Fit to scan* menu and press
   *Square to the object*. *See:* the patch changes shape on the wall; the status line says what
   it did.
3. At the wall, mark the four corners of the patch with masking tape.
4. Measure the four sides and both diagonals with the tape. Write them down.
5. Open *Fit to scan* again and press *Square as I see it*. Measure again.
6. Open *Fit to scan* and press *Make level*. Hold the spirit level, or look along a shelf line,
   against the top edge.

## What good looks like

- After *Square to the object*, opposite sides match each other and the two diagonals match
  each other within 2 % on the tape (on a 1 m square, within 2 cm).
- *Square as I see it* looks square from the camera's place but measures clearly narrower on a
  steep face (about a quarter at 40 degrees).
- *Make level* puts the top edge level with the room's real horizontal lines.
- One `Ctrl+Z` takes each press back.

## What a fail looks like, and what to note

- Diagonals that differ by more than 2 %, or a patch that looks like a kite.
- *Make level* that tilts the patch.
- A greyed-out *Fit to scan* with no reason given under it.
- Note: the six tape lengths, how steep the face is, which camera, a photo of the patch from
  the camera's place and one from in front of the face, the status line, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A face with only slanted books or a crooked picture: lumap should decline to level it rather
  than tilt it, and say so.
- A face seen almost straight on: the result should still be square, not jump or fail.
- A camera whose lens lumap has to guess (a network camera): check whether the error grows past
  2 %, and note the angle of the face.
- *Square, with a checkerboard* in the same menu: the squares on the wall should look square.

## Back to normal

- Peel the masking tape off. `Ctrl+Z` until the surface is gone, or delete it.

## Where this stands

- The to-do this sheet named when it was written, `straight-on-by-the-rooms-own-edges`, is not
  in `todo/` now; the feature is in the app.
