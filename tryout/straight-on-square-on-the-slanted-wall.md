---
id: straight-on-square-on-the-slanted-wall
title: Square to the object - a projected square on the most slanted face measures square by tape
status: untested
priority: 2
area: scan
gear: [projector, webcam]
session: camera-and-scan
todos: [straight-on-by-the-rooms-own-edges]
added: 2026-12-20
last_tested: ""
---

## Setup

- A scanned room where one face is seen at a steep angle by the camera (40 degrees or more), with real straight edges on it: a door frame, shelf edges, skirting or a picture frame.
- A tape measure, and a little masking tape to mark corners.

## Steps to try

1. Map a surface on the most slanted face and give it a plain white picture with a thin border.
2. In the surface inspector's Shape section press **Square to the object**.
3. On the wall, mark the four corners of the projected rectangle with masking tape.
4. Measure the four sides and both diagonals with the tape.
5. Press **Square as I see it** and measure again for comparison.
6. Press **Make level** and check the top edge against a spirit level or the shelf line.

## What good looks like

- After **Square to the object**, opposite sides match each other and the two diagonals match each other within 2 % on the tape (on a 1 m square, within 2 cm).
- **Square as I see it** looks square from the camera's place but measures clearly narrower on a steep face (about a quarter at 40 degrees).
- **Make level** puts the top edge level with the room's real horizontal lines.

## Edge cases to poke

- A face with only slanted books or a crooked picture: lumap should decline to level it rather than tilt it.
- A face seen almost straight on: the result should still be square, not jump or fail.
- A camera whose focal length lumap has to guess: check whether the error grows past 2 %; note the angle of the face.
