---
id: hidden-strip-lights-and-shadow-gap
title: Hidden Strip Lights edge glow, shadow gap, and Last Light sunset climb
status: untested
priority: 1
area: library
gear: [projector, stereo-or-surround]
session: dark-room-projector
todos: []
added: 2026-12-18
last_tested: ""
---

Takes about 25 minutes. Do not look into the projector's lens.

## Setup

- A dark room, the projector aimed at real shelves, picture frames or wall trim.
- A scanned show with at least two fitted surfaces (a shelf and a frame, or a frame and the
  wall). The projector's window open.
- A song with a clear beat, and speakers.

## Steps to try

1. In **Design** select the shelf's or the picture's surface. In the **Library** choose the
   filter *Light* and press **Hidden Strip Lights**. *See:* a soft glow on the wall round the
   thing, and the thing itself dark.
2. In its panel set *Where* to *All round*, *Under*, *Above* and *Sides* in turn. *See:* the
   glow moves to that side.
3. Move *Reach* from 20 to 300 and *Gap* from 0 to 20. *See:* the glow reaches further; the
   dark line between the thing and the glow gets wider.
4. Set *Colour* to *Warm white*, *Two colours* and *From what it shows*.
5. Turn on **Swell with music** and play the song. *See:* the glow breathes with the music.
6. In the **Library**, filter *Light*, press **Last Light**. Open **Ambient**, then *Timing,
   style & daylight*, and on the **Day strip** click along the ruler to peek at an evening
   hour, then a night hour. *See:* a sunset that goes down, then a small amber glow low down.

## What good looks like

- **Gap** keeps the glow off the thing: light hugs the wall and does not spill onto the frame's
  face.
- Where the projector's own shadow lies beside a raised thing, the glow starts past the shadow
  and the two sides look even.
- **Last Light** goes down warmly over the evening and settles into a low night glow (15 % at
  most), not a lit ceiling. It stays dark until morning.

## What a fail looks like, and what to note

- Glow on the object's face. A hard edge to the glow. One side much brighter than the other.
- **Last Light** that jumps in brightness, or lights up at night.
- Note: a photo from the sofa for each *Where*, the three numbers in the panel, the hour you
  peeked at, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- *Reach* 20 and 300 with *Gap* 0 and 20 on a slanted or curved surface.
- A shelf whose underside is in deep shadow: is *Under* still even?
- **Sunrise Wake** set on the bedside screen of the phone remote: the morning light comes up
  slowly with no white snap.
- **Blackout** (`B`) while it swells with music.

## Back to normal

- Click the Day strip's reset back to live time. `Ctrl+Z` until both lights are gone, or close
  the show without saving. Stop the song.

## Where this stands

- The to-dos this sheet named when it was written, `light-hidden-strip-lights` and
  `light-last-light`, are not in `todo/` now; both features are in the app.
