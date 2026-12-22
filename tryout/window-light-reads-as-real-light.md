---
id: window-light-reads-as-real-light
title: Window light - a window that is not there reads as real light on the wall
status: untested
priority: 2
area: library
gear: [projector, stereo-or-surround]
session: dark-room-projector
todos: [window-light-step-two]
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes, some of it at night. Do not look into the projector's lens.

## Setup

- The real projector on a plain matte wall with no window in it, the room dark or dim.
- One surface on that wall in **Design**, and a second on a door or a picture beside it if
  there is one.
- A real window's light on a sunny day (or a photograph of one) to compare with. A song with a
  strong bass line.

## Steps to try

1. In **Design** select the wall's surface. In the **Library** choose the filter *Looks* and
   press **Window light**. *See:* a soft slanted patch of four panes on the wall, with leaf
   shadows stirring in it.
2. Set *Time of day, 0 follows the clock* to 7, then 13, then 18, then 23. Look at the wall
   each time from the middle of the room and from both sides.
3. Set it back to 0 and leave it for a few minutes at night. *See:* about once a minute a car
   passes outside: two patches sweep across.
4. Turn *Animation speed* down to 0.3 and up to 3.
5. Turn on *Move with the music* and play the song.
6. Select both surfaces, put the look on them, tick *Share one picture*, and change the hour
   until the patch falls across the door's edge.

## What good looks like

- At 7 the patch is pink and long; at 13 short, nearly upright and white; at 18 long, orange
  and leaning the other way; at 23 faint and warm.
- No edge of the patch or of a pane looks drawn: the edges are soft, softer at the bottom, and
  the bars and leaf shadows still have a little light in them.
- The patch never comes near the edge of the surface, and nothing at all is lit at the
  surface's edge.
- The car's patches sweep across smoothly and are gone in about three seconds.
- At speed 0.3 the leaves barely stir; at 3 they toss; with music the branches sway with the
  bass.
- A guest who did not see it switched on looks round for the window.

## What a fail looks like, and what to note

- A hard edge, a lit frame round the surface, or a patch cut off by the surface's edge.
- Leaves that jump, or a car that stutters.
- Note: a photo at each hour from the sofa, beside your photo of real window light, the
  settings, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A very wide or very tall surface: the patch still fits inside with a margin and keeps its
  slant.
- A blue or green *Tint*: the light is tinted and still looks like light.
- *Reset this look*: its own colour, speed and music setting come back.
- Leave it on *0 follows the clock* across sunset and watch for a jump.

## Back to normal

- `Ctrl+Z` until the look is gone. Stop the song.

## Where this stands

- The to-do this sheet named when it was written, `look-window-light`, is not in `todo/` now;
  the feature is in the app. Open to-do for what comes next: `window-light-step-two`.
