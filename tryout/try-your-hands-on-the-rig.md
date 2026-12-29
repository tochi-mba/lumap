---
id: try-your-hands-on-the-rig
title: Try your hands - see what the camera reads of your hands, the seven signs, and quick hands in a dim room
status: untested
priority: 2
area: hands
gear: [webcam, projector]
session: camera-and-scan
todos: [hands-no-false-signs-in-a-full-room]
added: 2026-12-22
last_tested: ""
---

Takes about 15 minutes. You stand in front of the wall, in the projector's light: do not look
into the lens.

## Setup

- A webcam on a cable that sees you and the wall, and a scan made through it. The room as dim
  as it is for a show.
- The projector's window open on a show with a four-corner surface.
- Open **Perform**, tab *Control*, and find the *Camera* card.

## Steps to try

1. Press **Try your hands** on the *Camera* card. *See:* a window with the camera's picture.
2. Hold one hand up, open. *See:* points and lines drawn on your hand, a number beside it,
   and a white ring on the hand that draws.
3. Make each of the seven signs drawn in the window: pinch, open hand, fist, swipe left,
   swipe right, thumbs up, point. *See:* under the hand's number the name of the sign and a
   line that fills while you hold it; when it is full, a tick on that sign's drawing.
4. Step back until it says *Come closer*. *See:* the line gives the length of your palm in the
   picture and the length it needs. Step forward again.
5. Move your hand quickly across the picture. *See:* the line under the switches says that
   the camera is being set, then how short its pictures are; the hand is still followed.
6. Turn off **Set the camera for quick hands**. *See:* the camera's picture is as it was
   before, at once. Turn it on again.
7. Look at the wall while the window is open, and pinch at a corner of the surface. *See:*
   nothing in the show moves. Press **Done** (or `Escape`).

## What good looks like

- Every sign is read within about a second of holding it, and none is read that you did not
  make.
- The one line under the picture always says what is most in the way, in words you can act
  on (*No hand seen*, *Come closer*, *It is too dark*, *The camera is late*).
- Nothing in the show changes while the window is open, also for a sign you still hold as you
  close it.

## What a fail looks like, and what to note

- A sign that is never ticked, or a tick for a sign nobody made.
- A hand that is lost whenever it moves.
- Note: which sign, how far you stood from the camera, the line under the picture word for
  word, a photo of the window, the camera's make, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Two people, four hands: each hand keeps its number until it leaves the picture.
- Stand with the projector's light or a window behind you.
- A phone as the camera: *The camera is late* says by how much.
- Turn off **Follow hands**: nothing follows a hand anywhere in lumap until you turn it on.
- Cover the lens with your hand or a cap, then uncover it and turn the lights off: a covered lens says *The camera sees nothing: is the lens covered?* after a couple of seconds, while a dark room with things in it says *It is too dark*, and neither flickers.
- Turn on **Show the ring in a live show**, go live: the ring is on the wall. `Ctrl+Z` after
  the show takes it back.
- Wipe the paint with an open hand in *Paint with your hand*, then **Bring the paint back**.
- Go live with the window open: it closes.

## Back to normal

- **Follow hands** on, **Set the camera for quick hands** on, **Show the ring in a live show**
  off, the window closed.

## Where this stands

- New sheet, written from the app's words and the guide (Interactive, Hands); nobody has
  tried it on the rig.
- Open to-dos near it: `hands-no-false-signs-in-a-full-room`,
  `vision-ir-dark-room-presence-and-hands`.
