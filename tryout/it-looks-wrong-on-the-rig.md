---
id: it-looks-wrong-on-the-rig
title: It looks wrong - the first answer names the real cause on the real wall
status: untested
priority: 2
area: ui
gear: [projector, webcam]
session: dark-room-projector
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes. Do not look into the projector's lens when you defocus it.

## Setup

- The real projector open on a scanned, saved show with a film on one surface, the camera in
  place, the room dim.
- The film's file where you can find it, so you can rename it and name it back.
- A lamp you can shine on the wall.

## Steps to try

1. Open **Design**. Turn **Master** to 0. Press **It looks wrong**, beside the line about the
   wall above the canvas. *See:* one sentence that names Master, with **Turn up Master**. Press
   it. *See:* the wall comes back.
2. In the file manager rename the film's file. Press **It looks wrong** again. *See:* the
   missing film named, with **Find missing file...**. Follow it to the renamed file.
3. Nudge the projector by a few millimetres. Press **It looks wrong**, press *Pick what you
   see*, and pick **Slid off** from the six drawings. *See:* a sentence that the projector has
   moved since its scan, with **Re-align**. Press it.
4. Press **It looks wrong**, pick any drawing, and press *That did not help* until the list
   runs out, reading each sentence.
5. Cover or unplug the camera, press **It looks wrong** and pick **Frozen**.
6. Uncover the camera. Defocus the projector's lens a little and pick **Blurred**. Then shine
   the lamp on the wall and pick **Too dark**.

## What good looks like

- Master at 0 and the missing film are each named alone, before any drawings, with the one
  button that fixes them.
- After the bump, **Slid off** leads to **Re-align**, and the wall is right again after it.
- Every answer is one sentence and one button, and the six drawings stay on screen to try
  another.
- **Frozen** points at the stopped camera, not at the show.

## What a fail looks like, and what to note

- A wrong first answer (it blames the camera when Master is at 0).
- An answer with no button, or a button that does something other than it says.
- Note: what you had broken, the sentence word for word, the button, a photo of the wall, and
  the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Two faults at once (Master at 0 and a missing film): which comes first, and does the other
  follow after the first is fixed?
- A person standing in front of the wall while you pick **Slid off**.
- During a live show: nothing it offers changes the live show without asking.
- **Blackout** on: it should name the blackout first, with *End blackout*.
- `Escape` while the drawings are up.

## Back to normal

- Name the film's file back, focus the projector, lamp off, camera uncovered, Master where it
  was. If **Re-align** moved surfaces you did not want moved, `Ctrl+Z`.

## Where this stands

- The to-do this sheet named when it was written, `it-looks-wrong`, is not in `todo/` now; the
  feature is in the app.
