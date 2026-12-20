---
id: still-shadow-with-a-late-phone-camera
title: Shadow effects with a late phone camera, and a backlight pool that is black at the edges
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: [catch-a-still-shadow]
added: 2026-12-20
last_tested: ""
---

## Setup

- Darken the room, aim the projector at a plain wall and use the phone as the camera (one that
  lags about a second is the case that matters).
- Scan the wall, then add a moving show (a film or a busy generator) on the same projector.

## Steps to try

1. Add **Shadow fill** from the Room FX library on that projector, with the moving show behind it.
2. Walk out of the light and watch the wall for a minute with nobody in it.
3. Stand still in the middle of the light for a few seconds, then walk across it.
4. Switch the effect to **Shadow monsters** and repeat.

## What good looks like

- With nobody there, nothing lights up as if it were a shadow while the show moves.
- The backlight is a soft pool in the middle of the wall that fades to black well before every
  edge of the picture: no lit rectangle shows round the frame.
- A person standing still has their shadow filled; it follows them as they walk.

## Edge cases to poke

- Stand near an edge of the picture: the pool is dark there, so a shadow there is faint or gone.
- Lift the room light a little and check the pool still reads as a pool and not as a rectangle.
- Let the phone freeze for a moment, then come back: no stray shadow should be left behind.
