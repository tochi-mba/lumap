---
id: dome-over-your-mug-on-the-rig
title: Dome over Your Mug - snow inside the dome, settling on the real rim, and a shake that shows at once
status: untested
priority: 2
area: library
gear: [projector, controller]
session: dark-room-projector
todos: [depth-dome-over-your-mug]
added: 2026-12-20
last_tested: ""
---

## Setup

- A mug (or a jar) on a shelf or table in front of the wall, mapped as its own surface; a scan helps but the outline alone is enough.
- A PlayStation controller with motion connected, for the shake.
- Darken the room.

## Steps to try

1. In **Design**'s Library, under **Creatures & 3D**, put **Dome over Your Mug** on the mug's surface.
2. Watch for a minute: the dome's thin edge, its two drifting reflections and the wooden foot where it meets the ledge.
3. Try **Dome size** at `1.2`, `1.6` and `2.5`.
4. Set **What falls** to *Snow*, *Gold*, *Petals*, *Ash* and *By the hour*.
5. Shake the controller hard once, then press **Shake dome**, then pass a hand through the dome's light.
6. Turn **Matte surface** on and off on a shiny table and on a matte one.
7. Walk to the side of the room, about 24 degrees off straight on, and look again.

## What good looks like

- No flake ever lands outside the dome; flakes behind the mug are hidden by it and flakes in front light up as they cross it.
- Snow settles along the mug's real rim and on the ledge inside the ring.
- A shake throws everything up again within about a tenth of a second of the movement, with no lag you can see.
- With **Matte surface** off, the wooden foot stays on the wall side of the ledge and the shiny table shows no smear of light.
- From the side up to about 24 degrees the dome still reads as a dome; further round it reads as a glow behind the mug.

## Edge cases to poke

- A mug with no scan, only its mapped outline: the rim drift should still follow the outline's top edge.
- A rule or OSC message to `/source/<id>/shake` while the controller is off.
- **Take dome off**, then undo: the dome comes back with its settings.
