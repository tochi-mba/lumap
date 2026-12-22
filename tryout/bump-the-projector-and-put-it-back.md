---
id: bump-the-projector-and-put-it-back
title: Bump the projector - two photos put the picture back on the real wall
status: untested
priority: 1
area: scan
gear: [projector, webcam, phone]
session: dark-room-projector
todos: []
added: 2026-12-20
last_tested: ""
---

Takes about 30 minutes. Do not look into the projector's lens while you knock it. *Put it
back* lights small dots for about four seconds.

## Setup

- A saved show with the projector on its own display, scanned today, the camera in place and
  not touched since. The room dim.
- Three surfaces fitted to real things: a flat panel, a curved one (*Bend it* on a bowl or a
  round frame) and a door or a box face, each showing a picture with clear edges.
- The projector's window open. A phone with the phone remote open on a *Show operator* link,
  and a second one (or a private tab) on a *Guest* link.
- A phone photo of where each picture's corners sit on its thing, before you start.

## Steps to try

1. Knock the projector lightly: turn it about a degree and slide it a centimetre. *See:* every
   picture has slid off its thing.
2. In **Rig** press *Check & fine-tune...* and then *Did it move?* (or press **Go live** to open
   the check before going live). *See:* a sentence that says the projector moved, with **Put it
   back** beside it.
3. Press **Put it back**. *See on the wall:* about two dozen small dots, then the same dots
   dark. *See on screen:* a message that the projector was bumped and how many surfaces moved.
4. Press `Ctrl+Z`, then `Ctrl+Y`. *See:* every surface goes back to where the knock left it, as
   one step, then returns.
5. Zoom the projector a little (2 %) and press **Put it back** on the bar *The projector was
   bumped. Put the picture back?*.
6. Stand in front of the wall, covering most of the picture, and press **Put it back**.
7. Press **Blackout** (`B`). On the show phone press *Put it back* under *Projector bumped?*.
   Then try the same on the guest phone.
8. End the blackout. Leave the projector still, change the room's light (curtains open, a lamp
   on) and press **Put it back**.
9. Pull the box or a cabinet with a mapped face 30 cm out from the wall and press **Put it back**.

## What good looks like

- Step 3: two photos, and every picture lands back on its thing, sides within a camera pixel or
  two. The curved surface stays curved.
- Step 4: one step each way. After saving, closing and opening the show, the position check
  says the projector is where it was scanned, and nothing moves a second time.
- Step 5: the pictures fit again in one press.
- Step 6: nothing moves, and the message says it could not read enough dots and to step out of
  the light or scan again.
- Step 7: the wall stays black and lumap says to lift the blackout first. The guest phone has
  no such button, or is refused.
- Step 8: it says the projector has not moved, and nothing moves.
- Step 9: it says something in the room was moved, names that surface, and nothing moves.

## What a fail looks like, and what to note

- Pictures that land beside their things after **Put it back**, or a curved surface gone flat.
- Dots on the wall under **Blackout**.
- Surfaces that move when only the light or one thing changed.
- Note: before and after photos from the same spot, the exact message, which step, the status
  line, the scan's folder (`<show>.scan/<projector>/scan.toml`), and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A show scanned before this feature (no guard places in its `scan.toml`), steps 1 to 3: it
  should work the same.
- Knock the camera instead of the projector: the message should say the camera was moved, and
  the surfaces stay.
- Knock the projector hard (a few degrees): it should say to scan again, and change nothing.
- Start a cue running and look at **Put it back** at the top of the live screen: it is greyed
  out and says to stop the show first.
- Press `Escape` while the dots are up, and pull the camera's cable while they are up.

## Back to normal

- Push the cabinet back, set the zoom back, end the blackout, and press **Put it back** once
  more (or scan the room again if it says so). Save the show.

## Where this stands

- The to-do this sheet named when it was written, `bumped-put-it-back`, is not in `todo/` now;
  the feature is in the app. An open to-do near it: `tool-slide-the-room-home`.
