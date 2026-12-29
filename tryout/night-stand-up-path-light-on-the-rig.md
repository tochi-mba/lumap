---
id: night-stand-up-path-light-on-the-rig
title: Night stand-up path light - add the card in Automations and test in a real dark bedroom
status: untested
priority: 2
area: ambient
gear: [projector, webcam]
session: night-bedroom
todos: [night-stand-up-light-can-be-added]
added: 2026-12-29
last_tested: ""
---

Takes about 10 minutes. Run it in a real dim or dark bedroom with a camera that sees the floor
beside the bed.

## Setup

- Projector open on a show with a camera set up (and optionally a camera zone named `bedside`).
- **Automations** open in the **Ambient** workspace.

## Steps to try

1. Without a camera, open *More ideas* in **Automations**. *See:* **When someone gets up at night,
   light the way softly** is listed there with *Needs a camera*.
2. With a camera set up, find **When someone gets up at night, light the way softly** beside the
   night schedule card. *See:* the honest note about total darkness under it, and the
   **Movement wakes the room at night** switch when that setting is off.
3. Turn on **Movement wakes the room at night**, pick a camera zone if you have one, and press
   **Keep it**. *See:* the rule is added to the show.
4. Let the room go to sleep at night, then stand up outside the bed zone. *See:* a dim, warm amber
   glow fades in softly (no white flash, no words) and fades out again after about a minute.
5. Check during the day, during a live show, under **Blackout**, and with **Movement wakes the room
   at night** turned off. *See:* standing up does not light the wall in any of those cases.

## What a fail looks like, and what to note

- A bright white flash, words on the wall, or the glow firing while awake, live, or under Blackout.
- Note whether your camera saw movement in complete darkness or needed IR / dim ambient bounce.
