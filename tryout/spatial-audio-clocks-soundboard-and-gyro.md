---
id: spatial-audio-clocks-soundboard-and-gyro
title: Sound that comes from where the thing is - clock chimes, sounds from a wall, and the pointer's sound
status: untested
priority: 2
area: audio
gear: [stereo-or-surround, phone, projector]
session: audio-rig
todos: [sound-the-dead-custom-loop-goes, sound-the-dead-pin-chime-box-goes, menu-the-dead-gyro-slider-goes, sound-placed-by-hand]
added: 2026-12-18
last_tested: ""
---

Takes about 20 minutes. Keep the volume moderate. Not between 23:00 and 7:00: in the quiet
hours sounds are off (the line under the room's switch in **Ambient** says so).

## Setup

- Speakers set up with **Find my speakers** (the sheet `speakers-knock-wizard-and-surround`).
- A show with two walls far apart, left and right, an ambient scene with a clock piece on the
  left wall, and the projector's window open.
- The phone remote open on your phone as a *Full remote*, on the secure page.

## Steps to try

1. Open **Ambient**. Press the clock piece's settings button. Open *Piece audio & chimes* and
   pick a preset. Press *Test tick*, *Test minute* and *Test chime*. *Hear:* each from the left.
   *See:* a small pulse on the clock with the chime.
2. Move the clock to the right wall. Press *Test chime* again. *Hear:* it from the right.
3. On the phone open **Room**, *More*, **Sounds**. *See:* a small map of the room, and one
   line that says what your speakers can do (with two speakers: *Stereo speakers -- placing
   sounds on walls moves them left <-> right across the front.*).
4. Choose a sound (*Rain*, *Bell*), then tap a wall. *Hear:* it from that wall. Try *Play
   once* and *Keep playing*, and the *How far away* choice. Press *Remove* on a loop.
5. On the computer, in **Ambient**, find *Gyro pointer audio* (with the saved room
   Atmospheres), choose a style (*Air shimmer*, *Laser hum*, *Glass harp*, *Water ripple*) and
   press **Play test sweep (L -> R)**. *Hear:* the sound travel from left to right.
6. On the phone open *More*, **Point and draw**, aim by moving the phone, and sweep the spot
   across the walls. *Hear:* the sound follow the spot, louder the faster it moves, and silent
   when it rests.

## What good looks like

- Every sound comes from the side its thing is on, and moves smoothly when the thing moves,
  with no jump.
- On one speaker everything still plays, in the middle.
- With **Focus / Do Not Disturb** on, or in the quiet hours, chimes are silent; the visual
  pulse may stay.

## What a fail looks like, and what to note

- A chime from the wrong side, a click when a sound starts or stops, or distortion.
- A loop that plays on after *Remove*, or after the show has the room.
- Note: which speakers, where you sat, a phone recording, the line on the phone's map, and the
  newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Two phones pointing at once with the pointer's sound on: no distortion.
- A chime while the companion is speaking: neither is cut off harshly.
- Place more than 16 loops: the seventeenth is refused.
- Go live with a loop playing: it goes quiet while the show has the room, and comes back after.

## Back to normal

- Remove every loop on the phone's map (**Mute**, then *Remove*). Set *Gyro pointer audio*
  back. Move the clock back.

## Where this stands

- The pointer sound's custom loop is no longer in the list: it never played your file. An old show
  that has it says *Plain tone* and sounds as it did (`sound-the-dead-custom-loop-goes`).
- Two controls here do nothing and are being removed. *Memory-pin countdown
  chime* changes nothing: a pin that is due rings either way
  (`sound-the-dead-pin-chime-box-goes`). *Gyro sensitivity* of the menu on the wall changes
  nothing (`menu-the-dead-gyro-slider-goes`). Do not test them.
- The to-dos this sheet named when it was written (`sound-comes-from-where-it-is`,
  `phone-spatial-soundboard-minimap`) are not in `todo/` now. Open to-do near it:
  `sound-placed-by-hand`.
