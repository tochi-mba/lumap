---
id: first-light-on-the-rig
title: Light up my wall - from an empty computer to something on the real wall and a saved show
status: untested
priority: 1
area: ui
gear: [projector, webcam]
session: dark-room-projector
todos: []
added: 2026-12-22
last_tested: ""
---

Takes about 10 minutes a go, three goes. Do not look into the projector's lens. The middle
page shows stripes for about a minute.

## Setup

- The projector on, warm, with the desktop extended (Windows key and `P`, *Extend*). The camera
  in place, the room dim (closed curtains are enough).
- Somebody who has never used lumap, if there is one, and a watch. Say nothing while they do it.
- The welcome screen shows the large card only when there are no shows yet. Otherwise start
  from **Menu > Light up my wall**, or from the row under *Set up my room* on the welcome screen.

## Steps to try

1. Press **Light up my wall** and look at the wall, not at the screen. *See:* the whole wall in
   an even, warm light within a second or two. Nothing new on the laptop's screen.
2. Press **Yes, it glows**. Point the camera at the light and press **Look at my wall**. *See:*
   stripes for about a minute, then pictures to choose from and something playing on the wall.
3. Press three or four pictures. *See:* each one on the wall as it is pressed.
4. Press the name of a thing the camera found (a door, a shelf). *See:* the picture plays on
   that thing only. Press **The whole wall**. *See:* it plays everywhere again.
5. Press **Keep this one**, then **Open my show**. *See:* the editor, with the wall as it was.
6. Do it again without the camera (**Go on without a camera**): drag the four corners on the
   screen while you look at the wall. *See:* the light on the wall follows.
7. Do it again and close lumap on the page with the pictures. Open it again and press **Go on
   lighting up my wall**.

## What good looks like

- Under five minutes from the welcome screen to **Open my show**, and nobody has to ask what a
  word means.
- Each picture is on the wall as it is pressed, with no black gap and no sharp flash.
- *Trace the room* and *Snow* follow the real door, frames and shelves.
- After step 7 the wall plays what it played when lumap was closed.
- The show is in the `lumap` folder of your documents, named after the day.

## What a fail looks like, and what to note

- The warm light on the laptop's screen, or no light and no reason.
- A page that waits for ever, or a word the newcomer has to ask about (write the word down).
- Note: the time each page took, where the newcomer stopped or frowned, a photo of the wall, the
  words on the page, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Displays mirrored: the page asks for the Windows key and `P`, and goes on by itself after
  *Extend*.
- Switch the projector off while the wall glows, then on again: the page waits and comes back.
- Turn the camera away before **Look at my wall**: it says so and never waits for good.
- Turn a lamp on in the middle of the stripes.
- `Escape` on every page; **Back**, **Not now** and **I need help** on every page; and the whole
  way with only `Tab` and `Enter`.

## Back to normal

- Delete the test shows from the `lumap` folder in your documents if you do not want them. Open
  your own show again from **Menu > Recent shows**.

## Where this stands

- The to-do this sheet named when it was written, `first-light`, is not in `todo/` now; the
  feature is in the app.
