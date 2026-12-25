---
id: speakers-knock-wizard-and-surround
title: Speakers - what lumap finds, Find my speakers with three knocks, and songs all round
status: untested
priority: 1
area: audio
gear: [stereo-or-surround]
session: audio-rig
todos: [surround-live-after-restart, sound-odd-speakers-one-room]
added: 2026-12-18
last_tested: ""
---

Takes about 15 minutes. Each speaker plays three knocks: set the volume to a normal listening
level first, not loud. No projector is needed.

## Setup

- Your speakers connected and chosen as the Windows sound output: two speakers, or a 5.1 or
  7.1 set through a receiver or interface.
- No show live, and not between 23:00 and 7:00 (in the quiet hours the knocks wait until
  morning, and the card says so).
- Sit where you usually sit.
- Open **Menu > Settings...**, then *Speakers*.

## Steps to try

1. Read the top of the *Speakers* card. *See:* what lumap found (*Speaker layout*: Mono,
   Stereo, 4.0, 5.1 or 7.1) and one honest sentence about what that can do (with two: *Two
   speakers found -- set as left and right of the wall.*).
2. Press **Find my speakers**. *Hear:* three gentle knocks from one speaker. *See:* *Where did
   that come from? (Speaker 1 of ...)* and places to choose. Press the place it came from.
   Repeat for each. If one is silent press **I heard nothing**; **Replay knock** plays it again.
3. At the end a sound goes round the room. *See:* *Did it go round you?* Press **Yes, sounds
   right**, or **Do it again**.
4. If left and right were the wrong way round, turn on **Swap left and right** and press
   **Knock again** on the left speaker's row. *Hear:* it from the left now.
5. Play a stereo song (**Perform**, *Music* card). In Settings turn on **Songs all round**.
   *Hear:* the song also from the speakers behind you, a little quieter.

## What good looks like

- The layout lumap names is the one you have. On two speakers or one, nothing claims to place
  sounds behind you, and **Songs all round** is greyed out with *Connect a surround (4.0, 5.1,
  or 7.1) system to spread stereo songs around the room.*
- After the knocks, each speaker on the room drawing is where it really is, and the sweep goes
  round you in one direction.
- **Swap left and right** swaps at once, for songs and for game sounds alike.
- Bass goes to the subwoofer (its row says *Subwoofer (<80 Hz)*), and voices stay clear.

## What a fail looks like, and what to note

- A layout that is not yours (5.1 called Stereo). A sweep that jumps about.
- A knock so loud it startles. A wizard that waits for ever on a silent speaker.
- Note: the receiver or sound card, what Windows calls the output, the layout lumap named, a
  phone recording of the sweep, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Pull the speakers' plug, or change the Windows output, in the middle of the knocks:
  *Output unplugged (...) -- continuing with remaining speakers.* Then **Refresh outputs**.
- A noisy room, or the TV on: does it still finish?
- **Cancel setup** halfway: the old places are kept.
- **Songs all round** with one speaker only: the song plays as it did.
- Close lumap and open it: is the layout still there, and still used? (The open to-do
  `surround-live-after-restart`.)
- Try it during a live show: *Audio calibration pauses while a live show is running.*

## Back to normal

- Turn **Swap left and right** and **Songs all round** back as they were. Stop the song.

## Where this stands

- This sheet used to call the switch *L/R swap*. It is **Swap left and right**.
- The to-dos this sheet named when it was written (`sound-knock-where-are-your-speakers`,
  `sound-surround-set`) are not in `todo/` now. Open: `surround-live-after-restart`,
  `sound-odd-speakers-one-room`.
