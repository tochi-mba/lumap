---
id: night-stand-up-path-light-on-the-rig
title: Night stand-up path light - add the card in Automations and test in a real dark bedroom
status: untested
priority: 2
area: ambient
gear: [projector, webcam]
session: overnight-ambient
todos: [night-stand-up-light-can-be-added]
added: 2026-12-29
last_tested: ""
---

Takes about 10 minutes. Run it in a real dim or dark bedroom with a Kinect depth sensor, an IR
camera, or a webcam with a little ambient light that sees the floor beside the bed, plus your
bedside phone if you want to compare the dock shortcut.

## Setup

- Projector open on a show with a camera set up (a Kinect depth sensor, an IR camera, or a webcam
  with a dim night-light bounce; optionally a camera zone named `bedside`).
- **Automations** open in the **Ambient** workspace.
- Optional: a bedside phone open to the bedside screen (`/dock`).

## Steps to try

1. Without a camera, open *More ideas* in **Automations**. *See:* **When someone gets up at night,
   light the way softly** is listed there with *Needs a camera*.
2. With a camera set up, find **When someone gets up at night, light the way softly** beside the
   night schedule card. *See:* the honest note about total darkness under it (an ordinary webcam
   needs a little light, an IR camera, or a Kinect depth sensor), and the **Movement wakes the room
   at night** switch when that setting is off.
3. Turn on **Movement wakes the room at night**, pick a camera zone if you have one, and press
   **Keep it**. *See:* the rule is added to the show.
4. Let the room go to sleep at night, then stand up outside the bed zone. *See:* a dim, warm amber
   glow fades in softly (no white flash, no words) and fades out again after about a minute.
5. Check during the day, during a live show, under **Blackout**, and with **Movement wakes the room
   at night** turned off. *See:* standing up does not light the wall in any of those cases.

## What good looks like

- Standing up beside the bed while the room is asleep fades in a soft, warm amber path glow and
  fades it back down after about a minute without waking you with white light or text.
- During the day, during a live show, under **Blackout**, or with **Movement wakes the room at
  night** off, movement never triggers the path light.
- The setup card stays honest about what works in total darkness (Kinect depth sensor, IR camera,
  or a little ambient light) and works smoothly alongside the bedside phone screen.

## What a fail looks like, and what to note

- A bright white flash, words on the wall, or the glow firing while awake, live, or under Blackout.
- Note whether your sensor (Kinect depth, IR camera, or ordinary webcam) saw movement in complete
  darkness or needed dim ambient bounce.

## Edge cases to poke

- Roll over inside the `bedside` zone without standing up: it should not wake the path light if
  you scoped the rule away from the bed zone.
- Stand up again while the path light is fading out: it should hold softly without jumping bright.
- Unplug or cover the camera while asleep: presence must hold safely instead of flashing the wall.
- Tap **Path Light** on the bedside phone while a live show runs: it must refuse with *Not during
  a show*.
