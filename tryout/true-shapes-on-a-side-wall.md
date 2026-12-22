---
id: true-shapes-on-a-side-wall
title: A circle on a slanted wall measures round, and combined places make a true rectangle
status: untested
priority: 2
area: scan
gear: [projector, phone]
session: camera-and-scan
todos: [surfaces-in-true-perspective]
added: 2026-12-22
last_tested: ""
---

Takes about 15 minutes. Do not look into the projector's lens. The scan flashes stripes.

## Setup

- Aim the projector at a wall from one side, so the wall is clearly slanted to it. The wall needs
  long straight edges in the picture: a skirting board, a shelf, a door frame.
- Put something round (a clock, a plate) and one or two flat things (a picture, a sheet of card)
  on that wall. Have a ruler or a tape ready.
- The phone as the camera on a stand, room lights off, and a show you do not mind changing.

## Steps to try

1. Open **Rig** and press **Scan the room**. *See:* the result sheet.
2. In **Design**, pick **Tools > Pick Surface**, click the round thing and press *Make a surface*.
   *See:* the bottom line says it is square and level on the wall it is on, or that its shape is
   a guess.
3. Show a circle or a checkerboard on it. Measure on the wall: the circle's width and height.
4. Press **Find surfaces**, then *More* and *Combine into one surface*. Show a checkerboard on it
   and measure one field near each end, width and height, and both diagonals of the whole.
5. Undo, and combine again in a corner where the places are on two walls.

## What good looks like

- The circle's width and height agree within 3 %.
- The checkerboard's fields are equally wide at both ends, its sides are level and upright, and
  the two diagonals agree within 2 %.
- On two walls lumap says the places are not on one flat wall and makes a plain box.

## What a fail looks like, and what to note

- A circle that is an oval, fields that shrink to one side, or a top edge that slopes.
- Note: the measured numbers, what the bottom line said, a phone photo with the lights on, and
  the scan's folder (`<show>.scan/<projector>/`).

## Edge cases to poke

- A bare wall with no straight edges: lumap should say the shape is a guess.
- The camera far to one side: proportions lean on a guessed focal length, so note how far off
  they are.

## Back to normal

- Undo the test surfaces, or close the show without saving.
