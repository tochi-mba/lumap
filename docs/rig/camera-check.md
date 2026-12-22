---
updated: 2026-12-22
related: [camera.md, scan.md, several-cameras.md]
---
# Check that a camera sees the wall

A scan is only as good as what its camera sees. lumap can prove that a camera sees the projectors'
light before it scans, and says what to do when it does not.

## What the card says

Each camera's card in Rig says what it sees: *Sees all of it*, *Sees part of it*, *Does not see it*,
*Cannot tell* or *Sees the wall: not checked*. **Check now** finds out. Each projector in turn shows
a patchwork of large grey squares that swap for 7 to 10 seconds, and lumap looks for exactly that
rhythm and that arrangement in the camera's picture. A lamp, a television or light thrown back by
the room does not pass for it. When the light could be either, the card says *Cannot tell*. Where
something is wrong, the card says the one thing to do: turn the camera left, move it back, close the
curtains.

## Aim it by watching the wall

**Aim it**, on the *Camera* card, makes the wall tell you how to set the camera up, so you need not
walk back to the laptop. It needs a projector window that is open; when it is closed, the card offers
*Open it and check* and closes the window again afterwards.

- The same large squares swap on the wall. A square the camera sees gets a dot, one it does not see
  gets an empty ring.
- An arrow and a few words say what to do, as seen from the camera: *Turn it left*, *Move it back*.
  While you move the camera the wall says *Hold it still*. When it sees nothing the wall asks *Can
  you read this? Then turn the camera towards it.*
- When every square has a dot, the wall says *Got it* and the squares go away after three seconds.
- When something stands in the light, the card says where. When there is too much daylight or the
  picture comes too late, it says *Cannot tell* and why, never "turn the camera".

The card shows the same marks over the camera's picture and the same words. A soft tick marks each
change (*Aiming tick sound* turns it off), and a connected controller buzzes once at *Got it*. The
squares start grey, to be gentle on a phone in a dark room, and go up to white only when nothing was
found. *Stop aiming* or `Escape` ends it, and so do three minutes, a blackout and going live. Stay in
Rig while you aim: the squares only go on while the card is on screen.

## Before a scan

A scan checks the camera by itself first, unless it saw all of it already and has not moved. If the
camera sees nothing, the scan waits: *Check again* once the camera is turned, or *Scan anyway*.
*Scan without the check* skips it once; *Check that the camera sees the wall before a scan* in
Settings turns it off.

## How long an answer counts

An answer counts while the camera stands where it stood. Move it and the card says *Sees the wall:
not checked* after two seconds; put it back and the answer returns. Answers are kept beside the
show's scans.

## What a camera is for

*Looks at* says what a camera is for: *The wall*, *People in the room* or *A desk*. One that watches
people is never told that it misses the wall, and lumap does not scan with it. *It looks elsewhere
on purpose*, on the card or when a scan waits, sets it to *People in the room*.
