---
id: it-looks-wrong-on-the-rig
title: It looks wrong - the first answer names the real cause on the real wall
status: untested
priority: 2
area: ui
gear: [projector, webcam]
session: dark-room-projector
todos: [it-looks-wrong]
added: 2026-12-20
last_tested: ""
---

## Setup

- The real projector open on a scanned show with a film on one surface, the camera in place.
- Keep the film's file handy so you can rename it and put it back.

## Steps to try

1. Turn **Master** to 0, press **It looks wrong** beside the wall line in **Design**, and press its **Turn up Master** button.
2. Rename the film's file on disk so lumap cannot find it, press **It looks wrong** again and follow **Find missing file...**.
3. With nothing wrong that lumap can see without the camera, nudge the projector by a few millimetres, press **It looks wrong**, pick **Slid off** from the six drawings, and follow its first button.
4. Press **That did not help** until the list runs out, reading each sentence.
5. Unplug or cover the camera, press **It looks wrong** and pick **Frozen**.
6. Defocus the projector's lens a little and pick **Blurred**; shine a lamp on the wall and pick **Too dark**.

## What good looks like

- Master at 0 and the missing film are each named alone, before any drawings, with the one button that fixes them.
- After the bump, **Slid off** first says the projector has moved since its scan and offers **Re-align**, and the wall is right again after it.
- Every answer is one sentence and one button, and the six drawings stay on screen to try another.
- **Frozen** points at the stopped camera, not at the show.

## Edge cases to poke

- Two faults at once (Master at 0 and a missing film): check which comes first and that the other follows after fixing it.
- A person standing in front of the wall while you pick **Slid off**.
- Run it during a live show: check nothing it offers changes the live show without asking.
