---
id: bounced-light-is-not-a-surface
title: A shadow that only glows with bounced light is left unread, and dark wood still reads
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: [direct-light-decides]
added: 2026-12-20
last_tested: ""
---

## Setup

- Aim the projector into a corner so a pale wall takes most of the picture and a side wall
  beside it catches the light that bounces off it.
- Put a chair in front of the pale wall so it throws a shadow, and a dark wooden thing (a shelf,
  a box, a door) somewhere in the picture.
- Use the phone as the camera, room lights off.

## Steps to try

1. Scan the room as usual.
2. Open the scan's results and look at the readings on the side wall, behind the chair and on
   the dark wood.
3. Read the list of trouble spots under the scan.

## What good looks like

- The shadow behind the chair has no readings, even though it glows a little in the white photo.
- The side wall has no readings that land on the wrong part of the projector: no surface found
  there that belongs to the pale wall.
- The dark wood has readings like any other surface.
- Where bounced light flipped stripes, a trouble spot says *lit by bounced light* and what to do.

## Edge cases to poke

- Turn a room lamp on low and scan again: the dark wood should still read.
- Cover the pale wall with a dark cloth and scan again: the side wall should read normally and
  the bounced-light trouble spot should be gone.
- Defocus the projector a little: soft focus alone should not be called bounced light.
- Close the show and open it again: the shadow behind the chair is still shaded as out of the
  projector's reach in the scan results, and the dark wood is not.
