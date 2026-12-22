---
id: bounced-light-is-not-a-surface
title: A shadow that only glows with bounced light is left unread, and dark wood still reads
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes. Do not look into the projector's lens. The scan flashes stripes.

## Setup

- Aim the projector into a corner so a pale wall takes most of the picture and a side wall
  beside it catches the light that bounces off it.
- Put a chair in front of the pale wall so it throws a shadow, and a dark wooden thing (a shelf,
  a box, a door) somewhere in the picture. Have a dark cloth ready.
- The phone as the camera on a stand, room lights off.
- A saved show you do not mind scanning in.

## Steps to try

1. Open **Rig**, aim the camera with *Look through it*, and press **Scan the room**. Stay out
   of the light. *See:* stripes for a minute or two, then the result sheet.
2. On the result sheet look at three places in the picture: the side wall, behind the chair,
   and the dark wood. *See:* shading where the projector cannot reach, and numbered spots
   where the scan could not read the wall.
3. Point at each numbered spot. *See:* what happened there and what helps.
4. Press *Close*, save the show (`Ctrl+S`), close it and open it again. Open the scan's results
   again from Rig.

## What good looks like

- The shadow behind the chair has no readings, even though it glows a little in the white photo.
- The side wall has nothing that belongs to the pale wall: no surface found there that lands on
  the wrong part of the projector.
- The dark wood has readings like any other surface.
- Where bounced light flipped stripes, a spot says *lit by bounced light* and what to do.
- After opening the show again the shadow behind the chair is still shaded as out of the
  projector's reach, and the dark wood is not.

## What a fail looks like, and what to note

- A found surface in the chair's shadow or on the side wall that is really the pale wall's light.
- Dark wood with no readings, or called a shadow.
- Note: a screenshot of the result sheet, the words of each spot, a phone photo of the room
  with the lights on, the scan's folder (`<show>.scan/<projector>/`, the files `direct.png` and
  `glow.png` in it), and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Turn a room lamp on low and scan again: the dark wood should still read.
- Cover the pale wall with the dark cloth and scan again: the side wall should read normally and
  the bounced-light spot should be gone.
- Defocus the projector a little: soft focus alone should not be called bounced light (it is
  *Blurry*).

## Back to normal

- Take the cloth and the chair away, focus the projector again, and scan once more if this is
  your show room. Otherwise close the show without saving.

## Where this stands

- The to-do this sheet named when it was written, `direct-light-decides`, is not in `todo/`
  now; the feature is in the app.
