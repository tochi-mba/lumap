---
id: a-person-walks-through-a-scan
title: Walking through the light once during a scan leaves no hole, and the sheet says why it shoots again
status: untested
priority: 2
area: vision
gear: [projector, phone]
session: camera-and-scan
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes (four scans). Do not look into the projector's lens when you walk
through its light: look at the floor. The scan flashes stripes.

## Setup

- A dark room, the projector on a plain wall with a box or a picture frame on it.
- The phone as the camera, on a stand (a phone that runs about a second late is the case that
  matters). A room lamp you can reach.
- Any show. Nothing in it is changed if you press *Keep the old scan* at the end of each scan.

## Steps to try

1. Open **Rig**. On the *Camera* card press *Look through it* and aim the phone so the whole
   picture is in its view. *See:* the projector's light inside the camera's picture.
2. Press **Scan the room** once with nobody moving, as a reference. *See:* the scan sheet counts
   the photos; at its foot the re-shot count stays at 0 or 1.
3. Scan again. When the stripes are about half done, walk once across the light at an even
   pace. *See:* the line at the foot of the sheet says *Taking photos again: something moved in
   the light. Stay out of the light until the scan is done.*
4. Let it finish and look at the result where you walked.
5. Scan a third time and tap the phone's stand lightly halfway through the stripes. *See:* the
   line names *the camera moved*.
6. Scan a fourth time and switch the room lamp on halfway through the stripes. *See:* the line
   names *the room's light changed*, and white and black come up on the wall again.

## What good looks like

- Step 2: no pair is taken twice (0 or 1 re-shot).
- Step 3: the finished scan has no hole and no wrong patch where you walked.
- Step 5: the scan corrects itself or starts the stripes over, and found surfaces still sit on
  the box's edges.
- Step 6: the scan finishes.
- The rung of each pair taken twice names what spoiled its first try.

## What a fail looks like, and what to note

- A hole, a smear or a surface in the wrong place where you walked.
- A scan that goes round and round, or stops without saying why.
- The wrong reason named (a person called a late camera, a tap called a lamp).
- Note: which scan it was, the exact words at the foot of the sheet, the re-shot count, a
  screenshot of the result, and the newest `lumap-<id>.log` in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Stand still in the light for the rest of the scan: it gives up on that pair after two tries,
  never loops, and finishes.
- Walk through three or four times: at most eight pairs are taken again, then it carries on.
- A phone that freezes for a few seconds is named as a late camera frame, not as a person.
- Press `Escape` on the result: the new scan is put away and the show is as it was.

## Back to normal

- On each result press *Keep the old scan* if you do not want it. Lamp off, phone back on its
  stand.

## Where this stands

- The to-do this sheet named when it was written, `check-each-pair-and-shoot-again`, is not in
  `todo/` now; the feature is in the app.
