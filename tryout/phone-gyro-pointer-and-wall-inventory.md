---
id: phone-gyro-pointer-and-wall-inventory
title: Point at the walls with the phone, and On the walls - move, change and take off what is up
status: untested
priority: 2
area: remote
gear: [phone, projector]
session: phone-remote-sofa
todos: [menu-the-dead-gyro-slider-goes, menu-the-hidden-widget-buttons-setting-goes, remote-wall-in-your-hand]
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes, from the sofa. The pointer is a spot of light on the wall: do not aim
it at anybody's eyes, and do not look into the projector's lens.

## Setup

- A room with several fitted surfaces, the projector's window open, and an ambient scene with
  at least one clock, timer or film piece on a wall.
- The phone remote open on your phone on the **secure** (`https`) page, as a *Full remote*
  (see the sheet `known-phones-guest-isolation-and-resilience` for getting in). An iPhone can
  only aim by moving on the secure page.
- A second phone, for the last edge case.

## Steps to try

1. On the phone open the **Room** tab, *More*, **Point and draw**. Press **Aim by moving the
   phone** and allow motion if the phone asks. *See on the wall:* a spot of light that follows
   the phone.
2. Aim at the middle of the wall and press **Back to the middle**. *See:* the spot jumps to the
   middle, and from then on is where you point.
3. Press **Keep the light on**, then hold the phone still. *See:* the spot stays lit and rests;
   it does not shiver.
4. Press **Aim with a finger** and slide a finger on the pad. *See:* the spot follows the
   finger.
5. Aim at a piece on the wall and press **Pick up and move**. Aim at another wall and let go.
   *See:* the piece moves there. Aim at an empty place and press **Pin a note here**.
6. Go back and open **On the walls**. *See:* a small map of the walls with everything that is
   up. Tap a piece. *See:* a sheet called *Wall item* with *Move to wall*, *Small*, *Medium*,
   *Large*, *Bring forward*, *Send back* and *Remove*.
7. Tap the clock, timer or film piece. *See:* only the buttons that fit it (a film has *Play /
   Pause*; a clock has its chime and *Test chime on wall*).

## What good looks like

- The spot follows the phone smoothly, with little drift once it was put back to the middle.
- An iPhone on the plain page says *Aiming by moving the phone needs the secure page* and
  offers **Open the secure page**; aiming with a finger still works.
- A piece moved by pointing shows in its new place on the **On the walls** map at once, and on
  the computer.
- Each sheet has only the controls that piece can use, and stays in step with changes made on
  the computer.

## What a fail looks like, and what to note

- A spot that drifts away within seconds, jitters at rest, or lags behind the hand.
- A piece that vanishes when let go between two walls.
- A sheet with buttons that do nothing.
- Note: the phone and browser, which way of aiming, a short film of the wall, what the phone's
  page said, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Two phones aiming at once (up to four may): two spots, each its own, not fighting.
- Say no when the phone asks about motion: *This browser cannot tell how the phone moves: aim
  with a finger instead*, and the finger pad works.
- Lock a surface on the computer and try to move its piece from the phone.
- *How the pointer moves*: *Steady*, *Balanced*, *Snappy*; *Ignore small shakes*; *Up is down*.
- Go live on the computer: what may the phone still move?

## Back to normal

- Turn the light off (**Keep the light on** again; the page says *The light is off*). Remove
  the test note under **Wall notes**. Move the piece back, or `Ctrl+Z` on the computer.

## Where this stands

- This sheet used to name buttons *Reset center*, *Lock beam*, *Grab to move* and *Quick pin*.
  On the phone they are **Back to the middle**, **Keep the light on**, **Pick up and move**
  and **Pin a note here**.
- *Gyro sensitivity* of the menu on the wall changes nothing and is being removed (to-do
  `menu-the-dead-gyro-slider-goes`). A stored choice of a widget's menu buttons that nobody could
  reach is ignored now: every widget of a kind has the same buttons. If a setting under *How the
  pointer moves* on the phone changes nothing, that is new: write it down.
- The to-dos this sheet named when it was written (`phone-gyro-pointer-and-touchpad`,
  `phone-wall-inventory-and-item-menu`, `spatial-widget-and-media-controls`) are not in `todo/`
  now. Open to-do near it: `remote-wall-in-your-hand`.
