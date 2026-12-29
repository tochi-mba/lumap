---
id: use-phone-camera-and-borrow-colour
title: Use my phone as a camera, a second camera with a role, and Borrow a Colour
status: untested
priority: 1
area: camera
gear: [webcam, phone, projector]
session: camera-and-scan
todos: [camera-a-second-camera-takes-over-softly]
added: 2026-12-18
last_tested: ""
---

Takes about 30 minutes. Borrow a Colour puts a ring of white light on the wall, and you hold
something in it: keep your back to the projector and do not look into its lens.

## Setup

- The projector on the room's wall, a USB webcam, and a phone (Android or iPhone) that can
  work as a webcam. A dim room.
- A saved show with at least one surface, the projector's window open.
- Something flat with a strong colour: a scarf, an apple, a book.

## Steps to try

1. Open **Rig**. On the *Camera* card open **Use my phone**, press *Android* or *iPhone*, and
   follow the steps it lists on the phone. *See:* *Waiting for a camera...*, then *Found a new
   camera:* with the phone's name. Press *Use this phone camera*.
2. Press *Look through it*. *See:* the room through the phone, a moment late.
3. On the same card press *+ Add camera*. Pick the USB webcam as *Device*, pick a *Purpose*
   (*Second view*), give it a name and press *Save camera*. *See:* it is listed under
   *Additional & role cameras* with its state.
4. Press **Check now** on each camera. *See:* one of *Sees all of it*, *Sees part of it* or
   *Does not see it*, for each.
5. Press **Scan the room**. *See:* the scan sheet lists both cameras under *Participating
   cameras:*.
6. Open **Design**, tab **Library**, filter *Light*, and press **Borrow a Colour**. *See:* a
   ring of white light on the selected surface (or the largest). Keep the ring empty for a few
   seconds.
7. Hold the coloured thing in the ring, flat against the wall and still. *See:* the ring's rim
   fills in its colour; when it is full, the colour runs out over the surface along the room's
   real edges and settles into a soft pool. The computer says *Borrowed* and the colour's name.

## What good looks like

- The phone turns up by itself in step 1: no addresses to type.
- Each camera says truly what it sees of the projector's light.
- The borrowed colour is the thing's colour, steady, with no flicker as the camera adjusts.
- A hand, and things that are grey, white or in shadow, are not taken by themselves (*Take it
  as it is* takes them). Black is never taken.

## What a fail looks like, and what to note

- A phone that is plugged in and never found. A camera that says *Sees all of it* with its
  lens covered.
- A colour that flickers, or a white flash when the colour runs out.
- Note: which phone and which webcam app, the card's words, a short film of the ring, and the
  newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Lock the phone while lumap looks through it: the card says why there is no picture, and the
  picture is back about eight seconds after you unlock it.
- For the second camera set *Looks at* to *People in the room*: a scan should leave it out.
- In **Ambient**, *Presence fine tuning*, and *Less sensitive*, *Normal*, *More sensitive*:
  watch **I see someone**.
- On the phone remote: *More*, **Set up the room**, **Match object**. It should give the same
  *Borrowed* message on the computer.
- Unplug the main camera during a live show.

## Back to normal

- In the *Additional & role cameras* list press *Remove* on the second camera (undo brings it
  back). Choose your usual camera at the top of the card. `Ctrl+Z` takes Borrow a Colour off.

## Where this stands

- Built in `0.17.0` (`docs/rig/several-cameras.md`): if the main camera is nudged, frozen, or
  unplugged during a live show, a positively confirmed scanned second camera takes over hand
  tracking softly over 1 second, the camera pill and phone remote explain why, **Put it back**
  returns hands after 2 seconds of steadiness, **Scan again** is offered outside live shows,
  failed cameras rest with doubling pauses (2, 4, 8 s; 60 s on password rejection), and **Main**
  may watch for beam dimming once scanned.
- Not built yet: a separate role literally named *Backup*. The roles are *Main*, *Second view*,
  *Audience view*, *Drawing* and *Film only*. To-do `camera-a-second-camera-takes-over-softly`
  tracks the remaining rig check and follow-ups.
- The to-dos this sheet named when it was written (`use-my-phone-as-a-camera`,
  `light-borrow-a-colour`, `every-camera-earns-its-say`) are not in `todo/` now.
