---
id: phone-photos-upright-and-open-without-a-stall
title: Phone photos stand upright, stay sharp, and a big one opens without stopping the wall
status: untested
priority: 2
area: media
gear: [projector, phone]
session: dark-room-projector
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 15 minutes. Do not look into the projector's lens.

## Setup

- Copy a few photos straight off a phone to the laptop: one taken upright, one taken with the
  phone on its side, and the biggest the phone makes (48 megapixels if it has that mode).
- Rename a text file to `broken.jpg`.
- A show with a moving look or a film on one surface and an empty surface beside it, with the
  projector's window open.

## Steps to try

1. In **Design** drag the upright photo from its folder onto the empty surface. *See:* the
   surface lights up first, then shows the photo.
2. Look at the photo's small picture in the inspector on the right, and at the wall.
3. Drag the 48 megapixel photo onto the same surface, and watch the moving surface while it
   opens. *See:* the moving surface keeps moving; the photo's surface keeps what it showed
   until the new photo appears.
4. Drag the photo taken on its side onto the surface, then `broken.jpg`. *See:* for the broken
   one the surface stays as it was and lumap says on screen what is wrong.

## What good looks like

- Upright photos stand upright on the wall and in the small picture; sideways ones lie flat.
- While the big photo opens, the moving surface never pauses.
- The big photo looks sharp and does not sparkle at its edges when the surface is small.
- The broken file leaves the surface as it was, with no magenta pattern, and the show goes on.

## What a fail looks like, and what to note

- A photo on its side or upside down. A pause or a stutter on the moving surface.
- Sparkle or crawling at a small photo's edges. A magenta pattern on the wall.
- Note: which phone and photo size, a film of the wall while the big photo opens, the status
  line, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A very tall photo (a screenshot of a long page): it is shrunk to 4096 on its long side and
  keeps its shape.
- Save the show with the big photo in it, close and open it: note how long it takes to open.
- Copy a picture in another app and press `Ctrl+V` with the surface selected.
- Drag three photos at once onto one surface: lumap should offer to let them take turns.

## Back to normal

- `Ctrl+Z` until the surface is empty again, or close the show without saving. Delete
  `broken.jpg`.

## Where this stands

- The to-do this sheet named when it was written, `phone-films-just-work`, is not in `todo/`
  now; the feature is in the app.
