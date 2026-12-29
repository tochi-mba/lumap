---
id: every-reading-says-how-far-off
title: Every reading says how far off it may be - sure on clean stripes, unsure on dark and glossy things
status: untested
priority: 2
area: scan
gear: [projector, phone]
session: camera-and-scan
todos: [show-where-the-scan-is-unsure]
added: 2026-12-20
last_tested: ""
---

Takes about 25 minutes. Do not look into the projector's lens. The scan flashes stripes.
You can check this both on screen (**Show where the scan is unsure** on the scan finish sheet)
and directly in `cam2proj-error.png`.

## Setup

- The room as it is for a show, with something dark (a black speaker, dark wood) and something
  glossy (a framed print under glass, a shiny mug) in the projector's light, and a plain stretch
  of pale wall.
- The phone as the camera on a stand, room lights off. A saved show.
- An image viewer that can show one colour channel of a PNG (GIMP, Photoshop, IrfanView).

## Steps to try

1. Open **Rig** and press **Scan the room**. Stay out of the light until the result sheet shows.
2. Save the show (`Ctrl+S`). In the file manager open the folder beside the show file called
   `<show>.scan`, then the projector's folder in it. *See:* `cam2proj-error.png` beside
   `cam2proj.png`.
3. Open `cam2proj-error.png` and look at its blue channel only (the chance of being right:
   bright is sure).
4. Look at its red and green channels (the error across and down: darker is smaller).
5. Close the show and open it again. *See:* the scan loads, and the status line says nothing
   about a picture that does not fit.
6. In Rig press *Check & fine-tune...*, then *Sharpen unsure spots*, and let the close-up run on
   one unsure place. Open the file again.

## What good looks like

- The pale wall is bright blue all over, stripe edges included. Dark and glossy things are
  dimmer blue, and so are the edges of a shadow.
- Red and green are dark and even on the pale wall, lighter on dark things and where stripes
  were left unread.
- After the close-up, the place it read has no error kept (alpha 0 there).
- **Show where the scan is unsure** on the scan finish sheet highlights dark and glossy spots
  while leaving the clean pale wall clear.
- With a dark or glossy patch on a flat wall, **Grey by depth** and the fitted wall stay flat
  across the clean wall instead of tilting toward the bad patch, and stay the same after closing
  and reopening the show (and after a close-up replaces a spot).
- *Sharpen unsure spots* targets the dark and glossy items rather than clean stripe seams on
  the pale wall, and **Grey by depth** stays clean on the plain wall while dropping genuine
  misreads.

## What a fail looks like, and what to note

- A glossy or dark thing as bright blue as the plain wall (sure where it should not be).
- The plain wall dim or patchy.
- No `cam2proj-error.png` after a fresh scan, or a show that complains about it when it opens.
- Note: a copy of the scan's folder, a photo of the room with the lights on, and the newest
  log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A daylight scan: everything should be less sure, nothing sure where the stripes were faint.
- A bright wall bouncing light onto a side wall: the side wall's readings left unread, not sure.
- A show scanned before this version: it opens and behaves as before, with no
  `cam2proj-error.png`.

## Back to normal

- Close the image viewer. Nothing in the show was changed except by the close-up: `Ctrl+Z`
  takes that back.

## Where this stands

- **Show where the scan is unsure** on the scan finish sheet now highlights dark and glossy
  spots directly on screen, and the main wall fit, surface finder, local maps, close-up choices,
  lens bend, and **Grey by depth** relief all weigh by each reading's own error.
