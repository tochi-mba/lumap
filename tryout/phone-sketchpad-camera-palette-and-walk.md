---
id: phone-sketchpad-camera-palette-and-walk
title: Draw on a wall from the phone, Match object, and Walk the Room
status: untested
priority: 2
area: remote
gear: [phone, projector, stereo-or-surround]
session: phone-remote-sofa
todos: [remote-walk-the-room-loses-the-dead-chips]
added: 2026-12-18
last_tested: ""
---

Takes about 25 minutes, from the sofa. Walk the Room plays three knocks from each speaker:
keep the volume moderate. Do not look into the projector's lens.

## Setup

- The projector's window open on a room with fitted surfaces; speakers on.
- The phone remote open on the **secure** (`https`) page as a *Full remote* or *Room remote*,
  on a phone with a working camera.
- Something with strong colours nearby: a book cover, a cushion, a mug.

## Steps to try

1. On the phone open **Room**, *More*, **Point and draw**, **Draw on a wall**. Choose a wall
   under *Wall*. *See:* a pad in the shape of that wall.
2. Draw a circle on the pad. *See on the wall:* the line appears as you draw, and the circle is
   round.
3. Choose **Fades away** and draw quick arrows. *See:* each fades after about four seconds.
   Choose **Stays** and draw something to keep. *See:* it stays. Press **Undo**, then **Clear**.
   *See:* *Last stroke undone.*, then *The wall is clear again.*
4. Go back, open **Set up the room**, **Match object**. Press *Look at it with the camera*,
   point the phone at the coloured thing and take its colours. *See:* three colours. Tap one,
   then another, to swap them.
5. Press *Use them in the room*. *See:* the room's edge light, the lamp and the scene's tint
   take those colours, with no white flash. The phone says *Room palette applied*.
6. Open **Set up the room** again and press **Start** under *Walk the Room*. Tap a wall tile,
   type a plain name (bed wall, desk), press *Save wall name*. Press *Next: Room light*.
7. Choose *Pitch Dark*, *Cozy Lamp* or *Bright Daylight* (or let the phone's light sensor
   read it). Press *Next: Speakers*.
8. Sit in your main spot. Press **Knock next speaker**, point the phone at where the three
   knocks come from, press *Save aimed angle*. Repeat for each speaker, then press *Finish &
   save speaker layout*. *See:* *Saved speaker layout*.

## What good looks like

- A circle drawn on the phone is a circle on the wall, whichever way the phone is held.
- **Fades away** leaves nothing behind; **Stays** stays until **Clear**.
- The matched colours are the thing's own colours, and they arrive softly.
- The names and the speaker layout are there on the computer afterwards, and one `Ctrl+Z`
  there takes the layout back.

## What a fail looks like, and what to note

- Lines that land beside where you drew, or skew when the phone is turned.
- A white flash when colours are applied.
- A speaker step that hears nothing and does not say so (*Not heard* is the honest answer).
- Note: the phone and browser, a film of the wall while drawing, the three colours against
  the real thing, what the page said, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Turn the phone on its side while drawing.
- Leave Walk the Room halfway (*Close*): names already saved stay, nothing half-done is kept.
- **Match object** on the plain `http` link: the phone's own camera app opens instead (*Use a
  photo instead*), with no error.
- A guest phone: it may draw only when *Let guests draw* is on, and only on the walls chosen.
- Go live on the computer, then try **Match object**: nothing changes, and the computer says so.

## Back to normal

- **Clear** the drawing. On the computer `Ctrl+Z` takes back the speaker layout and the
  colours if you do not want them.

## Where this stands

- This sheet used to name *Wall Sketchpad*, *Laser Ink*, *Keep Sketch* and *Camera Palette
  Sampler*. On the phone they are **Draw on a wall**, **Fades away**, **Stays** and **Match
  object**.
- Nothing reads the *Walk the Room* chips for the part of the room. Do not judge them: they are
  being removed (to-do `remote-walk-the-room-loses-the-dead-chips`).
- The to-dos this sheet named when it was written (`phone-wall-sketchpad-and-laser-ink`,
  `phone-camera-palette-sampler`, `phone-room-calibration-and-sound-walk`) are not in `todo/`
  now.
