---
id: dome-over-your-mug-on-the-rig
title: Dome over Your Mug - snow inside the dome, settling on the real rim, and a shake that shows at once
status: untested
priority: 2
area: library
gear: [projector, controller]
session: dark-room-projector
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes. Do not look into the projector's lens when you pass a hand through
the light.

## Setup

- A mug (or a jar) on a shelf or table in front of the wall, with its own surface fitted round
  it in **Design**. A scan helps, but the outline alone is enough.
- A PlayStation controller (DualSense or DualShock 4) connected, for the shake.
- A dark room, the projector's window open.

## Steps to try

1. In **Design** select the mug's surface. In the **Library** choose the filter *Creatures &
   3D* and press **Dome over Your Mug**. *See:* a thin glass dome on the wall round the mug,
   with flakes falling inside it. What the surface showed is still there.
2. Watch for a minute: the dome's thin rim, its two drifting reflections and the wooden foot
   where it meets the ledge.
3. In the dome's panel set **Dome size** to `1.2`, `1.6` and `2.5`.
4. Set **What falls** to *Snow*, *Gold*, *Petals*, *Ash* and *By the hour*.
5. Shake the controller hard once. Then press **Shake dome**. Then pass a hand through the
   dome's light. *See each time:* everything that had settled is thrown up again.
6. Turn **Matte surface** on and off, on a shiny table and on a matte one.
7. Walk to the side of the room, about 24 degrees off straight on, and look again.

## What good looks like

- No flake ever lands outside the dome; flakes behind the mug are hidden by it and flakes in
  front light up as they cross it.
- Snow settles along the mug's real rim and on the ledge inside the ring.
- A shake shows within about a tenth of a second, with no lag you can see.
- With **Matte surface** off, the wooden foot stays on the wall side of the ledge and a shiny
  table shows no smear of light.
- From the side, up to about 24 degrees, the dome still reads as a dome; further round it reads
  as a glow behind the mug.

## What a fail looks like, and what to note

- Flakes on the mug's face or outside the dome. Snow that settles in mid-air beside the rim.
- A shake that shows late, or not at all.
- Note: a short film from the sofa and one from the side, the settings in the panel, whether
  the mug was scanned, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A mug with no scan, only its outline: the drift still follows the outline's top edge.
- Switch the controller off and send `/source/<id>/shake` from a rule or by OSC.
- **Take dome off**, then `Ctrl+Z`: the dome comes back with its settings.
- Play music: the dome stirs gently on the bars.

## Back to normal

- Press **Take dome off**. Switch the controller off.

## Where this stands

- The to-do this sheet named when it was written, `depth-dome-over-your-mug`, is not in `todo/`
  now; the feature is in the app.
