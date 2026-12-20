---
id: a-person-walks-through-a-scan
title: Walking through the light once during a scan leaves no hole, and the sheet says why it shoots again
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: [check-each-pair-and-shoot-again]
added: 2026-12-20
last_tested: ""
---

## Setup

- Darken the room, aim the projector at a plain wall with a box or a frame on it, and use the
  phone as the camera (one that lags about a second is the case that matters).
- Open Rig, then *Camera*, and aim the phone so the whole picture is in its view.

## Steps to try

1. *Scan the room* once with nobody moving, as a reference. Note the re-shot count on the sheet.
2. Scan again. When the stripes are about half done, walk once across the light at an even pace.
3. Watch the line at the foot of the scan sheet while the scan takes photos again, then let
   it finish.
4. Scan a third time and tap the phone or its stand lightly halfway through the stripes.
5. Scan a fourth time and switch a room lamp on halfway through the stripes.

## What good looks like

- Step 1: no pair is re-shot (the count stays at 0 or 1).
- Step 2: the line says *Taking photos again: something moved in the light* and what to do;
  the finished scan has no hole or wrong patch where you walked.
- Step 4: the line says *the camera moved*; the scan corrects itself or starts the stripes
  over, and the surfaces still sit on the box edges.
- Step 5: the line says *the room's light changed*; white and black are taken again and the
  scan finishes.
- The rung of each pair taken twice names what spoiled its first try.

## Edge cases to poke

- Stand still in the light for the rest of the scan: it gives up on that pair after two tries,
  never loops, and finishes.
- Walk through three or four times: at most eight retakes, then it carries on.
- A phone that freezes for a few seconds is named as a late camera frame, not as a person.
