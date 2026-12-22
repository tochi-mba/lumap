---
id: controller-gyro-radial-menu-and-grab
title: Point and paint with a controller, Grab & move in the room, and menus and buttons on the wall
status: untested
priority: 2
area: controllers
gear: [controller, projector, stereo-or-surround]
session: party-multiplayer
todos: [paint-recentre-the-controller, focus-you-can-see-and-menus-without-a-mouse]
added: 2026-12-18
last_tested: ""
---

Takes about 30 minutes. You point a controller at the wall from the room: stand to the side
of the beam and do not look into the projector's lens.

## Setup

- A DualSense or DualShock 4 (they have motion sensors) and, if you have one, an Xbox
  controller (it has none). Speakers on.
- A scanned show with two or three walls, an ambient scene with a clock or a note on one
  wall, and the projector's window open.
- Put the DualSense on a table for two seconds first: lumap steadies it while it lies still.

## Steps to try

1. Open **Design**, tab **Library**, filter *Room FX*, and press **Paint with light**. In its
   panel set *Draw with* to *Controller (hold trigger to draw)*. *See:* a pill, *Waiting for 2 s
   still on a table...*, then *Calibrated*.
2. Point the controller at the wall and hold its trigger. *See:* a line of paint where you
   point. Change the brush (*Neon*, *Ink*, *Sparkle*, *Rainbow*) and *Degrees across wall*.
   Draw a little off the middle, keep the trigger held, point at the middle of the picture and
   press a stick in. *See:* the next line starts in the middle, with none drawn on the way. Do
   the same with *Recentre* on the laptop.
3. Open **Ambient**. Turn on **Grab & move in the room**. Open *Grab & snap options* and tick
   *Controller gyro pointer* and *Controller stick / buttons*.
4. Point at the clock, hold the trigger, move to another wall and let go. *See:* the clock
   moves there. *Feel:* a light tick as it crosses an edge.
5. With the Xbox controller: press `L1` or `R1` to choose a piece, move it with the left stick
   or D-pad, press A to drop and B to cancel.
6. Turn on **Wall controls & menus**. Point at a piece and open its menu (stick, pointer, or
   hold still on it). *See:* a round menu on the wall with a ring that fills while you dwell.
   Choose something, then open it again and cancel.
7. In that card open *Wall Buttons* and press *+ Add wall button*. Place it by the door. Point
   at it and press. *See:* it does its action once.
8. Under the saved room Atmospheres choose an *Interaction sound pack* and set *Interaction
   sound volume*. Grab and drop again. *Hear:* a sound for the grab and for the drop.

## What good looks like

- The pointer is where the controller points and does not shiver at rest.
- A piece held on the edge between two walls stays on one of them: it does not flicker between
  the two.
- Menus are readable from the sofa and close cleanly on a choice and on cancel.
- A wall button pressed twice quickly acts once.

## What a fail looks like, and what to note

- A pointer that drifts off within seconds, or paint that lands beside where you point.
- A piece that vanishes, or stays "held", when the controller is switched off.
- Note: which controller and how it is connected (cable or Bluetooth), a film of the wall, the
  pill's words, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Switch the controller off in the middle of a grab, and with a menu open.
- Change from cable to Bluetooth: no second controller should appear and take a seat.
- With the Xbox controller choose *Controller (hold trigger to draw)*: it is greyed out, with
  *Needs a PlayStation or gyro-capable controller (no gyroscope reported)*.
- Start a game or go live: grabbing and menus pause by themselves.

## Back to normal

- Turn **Grab & move in the room** and **Wall controls & menus** off if they were off. Remove
  the test wall button. `Ctrl+Z` takes the paint effect off; *Clear the paint* wipes it.

## Where this stands

- *Recentre* while painting is written, not built or run yet, and the wall shows no mark in the
  middle when it is pressed. To-do: `paint-recentre-the-controller`.
- Pointing a controller at the place where it will stand as a lamp has its own sheet:
  `point-a-controller-at-its-place`.
- The to-dos this sheet named when it was written (`point-with-the-controller`,
  `spatial-item-menu-and-radial-controls`, `spatial-interaction-sound-effects`) are not in
  `todo/` now.
