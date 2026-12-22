---
id: point-a-controller-at-its-place
title: Controllers as lamps - point each controller at the place where it stands
status: untested
priority: 2
area: controllers
gear: [controller, projector]
session: party-multiplayer
todos: []
added: 2026-12-22
last_tested: ""
---

Takes about 15 minutes. You stand in the room and point at the wall: stand to the side of the
beam and do not look into the projector's lens.

## Setup

- A DualSense or DualShock 4 (it has motion sensors and a light), and an Xbox controller if
  you have one (it has neither).
- The projector's window open on a room with fitted surfaces, and no show running.
- Put each controller where it will stand as a lamp: on a shelf, by the bed.
- Open **Interactive** and find **Controllers and roles**. Press *Use as a lamp* on the card
  of each controller that will stand in the room.

## Steps to try

1. Lay the DualSense on a table for two seconds, then pick it up. On its card press **Place
   it**. *See on the wall and the canvas:* a ring in that lamp's colour; the controller's
   light turns the same colour.
2. Point the controller at the middle of the wall and press **Recentre** (or press a stick
   in). *See:* the ring jumps to the middle, and from then on is where you point.
3. Point at the place on the wall nearest to where the controller will stand, and pull the
   trigger. *See:* the ring fills and stays. *Feel:* a tap in your hand.
4. Put the controller down in its place. *See:* the wall round that place takes up the lamp's
   colour, as if the controller lit it.
5. Press **Place the lamps**, over the cards. *See:* one lamp after another lights up: that is
   the one to pick up. Place two, then press **Stop placing** (or `Escape`). *See:* the two
   keep their places; the rest keep what they had.
6. With the Xbox controller press **Place it**. *See:* a ring that does not follow it. Drag
   the ring on the canvas to the spot, or click the spot.

## What good looks like

- The ring is where the controller points, steady, in the controller's own colour.
- A placed lamp lights the wall at the place you chose, and stays there after lumap is closed
  and opened again.
- One `Ctrl+Z` takes one placing back.

## What a fail looks like, and what to note

- A ring that drifts while you hold still, or lands on the wrong wall.
- A lamp whose glow is nowhere near the controller.
- Note: which controller, cable or Bluetooth, a photo of the wall with the controller in
  shot, the card's words, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Start placing, then start a show: the show ends the placing, and the ring is never on the
  wall during a show. **Place it** waits while a show runs.
- Switch the controller off while its ring is up.
- Point right off the wall and pull the trigger.
- Two people placing two controllers at the same time.
- With a camera connected press *Locate all lamps* and compare the places: the camera's
  place takes over from the one you pointed at.
- A lamp with no place: hold its trigger and point. The effects round the lamp come to where
  you point.

## Back to normal

- `Ctrl+Z` for each placing you do not want. Press *Play with it* on each card to make the
  controller a player again. Switch the controllers off.

## Where this stands

- New sheet, written from the app's words and the guide (Ambient, Controller lamps); nobody
  has tried it on the rig. No open to-do.
