---
id: continue-last-night-on-the-rig
title: Continue last night - one button puts last night's show back on the real wall
status: untested
priority: 2
area: ui
gear: [projector, webcam]
session: dark-room-projector
todos: [continue-last-night]
added: 2026-12-20
last_tested: ""
---

## Setup

- A saved, scanned show with the projector on Display 2, the camera in place, the ambient scene on and a cue on the wall.
- Master at something you can recognise (70%), and the **Perform** workspace open.

## Steps to try

1. Close lumap the normal way, wait a few seconds, and open it again.
2. On the welcome page, read the *Continue last night* card, then press **Put last night's show back on the wall**.
3. Watch the wall and the line above the canvas until the position check has finished, and leave the sentence there for a minute.
4. Press **Noted**.
5. Close lumap again, turn the projector off, open lumap and press the button again. Then turn the projector on.
6. Close lumap with **Blackout** on, open it again and press the button.

## What good looks like

- The show opens in **Perform** with the projector window full screen on Display 2, master at 70%, the same cue chosen and the ambient scene up as it was.
- Show mode stays off: nothing goes live until **Go live** is pressed.
- The wall shows a short white then black, and the sentence beside the wall line says what came back and whether the projector moved. It stays there until **Noted**, not for a few seconds.
- With the projector off, the sentence says *Turn on the projector. It starts by itself when it appears.*, nothing opens on the laptop screen, and the window jumps onto the projector, full screen, when it is turned on; then the check runs.
- Under Blackout the wall stays black and the sentence says the check waits for the blackout to end.

## Edge cases to poke

- Plug the projector into another port (Windows calls it Display 3): it should still open there, found by its size.
- Plug in a second screen of the same size as the projector: lumap should ask to identify the displays instead of guessing.
- Press the button while another show with unsaved changes is open: the save question comes first, and nothing opens until it is answered.
- Nudge the projector a few millimetres before pressing the button: the sentence should say it moved.
