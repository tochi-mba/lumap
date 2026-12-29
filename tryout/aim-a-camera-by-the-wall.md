---
id: aim-a-camera-by-the-wall
title: Set a camera up by watching the wall until it says Got it
status: untested
priority: 1
area: camera
gear: [webcam, phone, projector]
session: camera-and-scan
todos: [aim-a-camera-by-the-wall]
added: 2026-12-29
last_tested: ""
---

Takes about 15 minutes. Keep your back to the projector lens while watching the wall.

## Setup

- A projector connected to the computer and placed on a display, aimed at a wall with normal room clutter.
- A USB webcam or a phone acting as a camera.
- Optional: a game controller for the **Got it** buzz, and a second phone opened to a `Full` or `Room` phone remote link.

## Steps to try

1. Open **Rig** (or press `Ctrl+K`, type **Aim the camera**, and press `Enter`).
2. Start with the camera pointed away from the wall (for example at a sofa). *See:* the wall asks **Can you read this? Then turn the camera towards it.** in large text, and the phone remote shows the same prompt.
3. Answer **Do you see light squares on the wall?** with **No** and verify **Bring the window to the front** appears, then switch back.
4. Slowly turn the camera towards the wall. *See:* while moving, the wall says **Hold it still**; when held still with part of the wall visible, steady signal dots mark seen squares, empty rings mark unseen squares, and a large arrow with at most four words (**Turn it left**, **Turn it right**, **Move it back**) points from the camera's perspective.
5. Hold your hand or a book in front of one corner of the beam. *See:* the card says something is in the light in that area, not "turn the camera".
6. Move the camera until every square has a dot. *See:* the border turns signal, the wall says **Got it**, a soft tick plays on each change, the controller buzzes once, and aiming ends by itself about 3 seconds later.
7. Start aiming again and toggle **Aiming tick sound** and **Aiming buzz** off. Verify silence and no buzz on **Got it**.
8. Start aiming again with the projector window closed. *See:* **The projector's window is closed.** with **Open it and check**; pressing `Esc` closes the window again.
9. Turn on **Blackout** while aiming. *See:* the wall goes dark at once and the Camera card explains why aiming stopped with **End blackout**.

## What good looks like

- You can aim the camera completely without looking back at the laptop.
- First answer arrives after about 3.2 s plus the camera delay; updates follow after about 2 s of holding still.
- Dots, rings, arrow, and words match across the wall, the desktop camera preview, and `Full`/`Room` phone remote links.
- Dark room starts gently (60 % grey) and goes brighter only if a full round finds nothing.
- In daylight, faint light still adds up over 6.4 s or says **Cannot tell** (never "turn the camera").

## What a fail looks like, and what to note

- A camera turned away from the wall getting a false **Turn it left** or **Got it**.
- Dots flickering or flipping between seen and unseen while the camera is still.
- Phone remote lagging or missing the overlay on a `Full` or `Room` link, or showing it on a `Guest` link.
- Note: camera type, room brightness, delay shown on the card, exact words seen, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Daylight or bright window washing out the wall: lumap should accumulate faint light over about 6.4 s or say **Cannot tell** instead of telling you to turn the camera.
- Unplug the camera or lock a phone camera mid-aim: aiming should pause honestly rather than keeping stale dots or claiming **Got it**.
- Open a `Guest` phone remote link while aiming: the live dots, arrow, and words must appear on `Full` and `Room` links only, never on `Guest`.
- Toggle **Aiming tick sound** and **Aiming buzz** rapidly while moving the camera, and verify starting a show or pressing `Esc` cancels aiming cleanly.
- Press `Ctrl+K` and run **Aim the camera** again after **Blackout** ends to confirm it starts fresh from a clean grey grid.
