---
id: every-reading-says-how-far-off
title: Every reading says how far off it may be - sure on clean stripes, unsure on dark and glossy things
status: untested
priority: 2
area: scan
gear: [projector, phone]
session: camera-and-scan
todos: [honest-error-on-every-reading]
added: 2026-12-20
last_tested: ""
---

## Setup

- The room as it is for a show, with something dark (a black speaker, dark wood) and something glossy (a framed print under glass, a shiny mug) in the projector's light.
- A plain stretch of pale wall.
- An image viewer that can show one colour channel of a PNG.

## Steps to try

1. Run a full scan of the projector.
2. Open the scan's folder and find `cam2proj-error.png` beside `cam2proj.png`.
3. Look at its blue channel (the chance of being wrong; bright is sure).
4. Look at its red and green channels (the error across and down; darker is smaller).
5. Reopen the show and check the file is still read (the scan loads without complaint).
6. Run a close-up check on one unsure place and look at the file again.

## What good looks like

- The pale wall is bright blue all over, stripe edges included; dark and glossy things are dimmer blue, and the edges of a shadow too.
- Red and green are dark and even on the pale wall, lighter on dark things and where stripes were left unread.
- After the close-up, the place it read has no error kept (alpha 0 there): its readings fall back to their bands.

## Edge cases to poke

- A daylight scan: everything should be less sure, nothing should read as sure where the stripes were faint.
- A scan of a scene with a bright wall bouncing light onto a side wall: the side wall's readings left unread, not called sure.
- A show scanned before this version: it opens and behaves as before, with no `cam2proj-error.png`.
