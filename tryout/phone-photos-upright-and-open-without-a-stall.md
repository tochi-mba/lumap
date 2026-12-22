---
id: phone-photos-upright-and-open-without-a-stall
title: Phone photos stand upright, stay sharp, and a big one opens without stopping the wall
status: untested
priority: 2
area: media
gear: [projector, phone]
session: dark-room-projector
todos: [phone-films-just-work]
added: 2026-12-20
last_tested: ""
---

## Setup

- Copy a few photos straight off a phone to the laptop: one taken upright, one taken flat, and
  the biggest the phone makes (48 megapixels if it has that mode).
- Open a show with a moving generator or film on one surface and an empty surface beside it,
  and put it on the projector.

## Steps to try

1. Add the upright photo to the empty surface while the show plays.
2. Look at its thumbnail in the inspector and at the wall.
3. Add the 48 megapixel photo the same way, watching the moving surface while it opens.
4. Change the surface to the flat photo, then to a file that is not a picture (rename a text file
   to `.jpg`).

## What good looks like

- Upright photos stand upright on the wall and in the thumbnail; flat ones lie flat.
- While the big photo opens, the moving surface keeps moving without a pause, and the photo's
  surface keeps what it showed until the photo appears.
- The big photo looks sharp and does not sparkle at its edges when the surface is small.
- The broken file leaves the surface as it was, the console says why, and the show goes on.

## Edge cases to poke

- A very tall photo (a screenshot of a long page): it is shrunk to 4096 on its long side and keeps
  its shape.
- Open a saved show that has the big photo in it and note how long the show takes to open.
