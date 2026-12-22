---
id: continue-last-night-on-the-rig
title: Continue last night - one button puts last night's show back on the real wall
status: untested
priority: 2
area: ui
gear: [projector, webcam]
session: dark-room-projector
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 20 minutes. The position check lights the whole wall white for a moment: do not
look into the projector's lens.

## Setup

- A saved, scanned show with the projector on its own display (set to *Extend*), the camera in
  place, the ambient scene on and a cue on the wall.
- Master at something you can recognise (70 %), and the **Perform** workspace open.
- A dim room.

## Steps to try

1. Close lumap the normal way (the window's X), wait a few seconds, and open it again. *See:*
   the welcome screen with the card *Continue last night*.
2. Read the card, then press **Put last night's show back on the wall**. *See on the wall:* the
   show, then a short white and black. *See on screen:* **Perform**, and one sentence beside
   the line about the wall, above the canvas.
3. Leave the sentence there for a minute. *See:* it stays.
4. Press **Noted**. *See:* the sentence goes.
5. Close lumap again, turn the projector off, open lumap and press the button again. *See:*
   *Turn on the projector. It starts by itself when it appears.* and nothing new on the laptop's
   screen. Then turn the projector on.
6. Press **Blackout** (`B`), close lumap, open it again and press the button.

## What good looks like

- The show opens in **Perform** with the projector's window full screen on the projector,
  Master at 70 %, the same cue chosen and the ambient scene up as it was.
- Show mode stays off: nothing goes live until **Go live** is pressed.
- The sentence says what came back and whether the projector moved, and stays until **Noted**.
- Step 5: the window jumps onto the projector, full screen, when it is turned on; then the
  check runs.
- Step 6: the wall stays black, and the sentence says the check waits for the blackout to end.

## What a fail looks like, and what to note

- The projector's picture on the laptop's own screen, even for a moment.
- Master, the cue or the ambient scene different from last night.
- A show that goes live by itself, or a white wall under **Blackout**.
- Note: a photo of the wall and of the laptop's screen, the sentence word for word, which
  step, and the newest log in `%LOCALAPPDATA%\lumap\logs` (**Menu > Help > Save a report** makes
  a folder of the run before this one).

## Edge cases to poke

- Plug the projector into another socket (Windows then calls it Display 3): it should still
  open there, found by its size.
- Plug in a second screen of the same size as the projector: lumap should ask you to press
  *Identify* in Rig instead of guessing.
- Press the button while another show with unsaved changes is open: the save question comes
  first, and nothing opens until it is answered.
- Nudge the projector a few millimetres before pressing the button: the sentence should say it
  moved.
- Press *Start fresh instead*: the card goes and the show file is still there.

## Back to normal

- End the blackout (`B`), plug the projector back into its usual socket, press **Noted**.

## Where this stands

- The to-do this sheet named when it was written, `continue-last-night`, is not in `todo/` now;
  the feature is in the app.
