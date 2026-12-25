---
id: room-games-play-on-the-wall
title: Play Echo the Room, Cool Wall, Paint the Room, Beat Catch, and Mote Fetch on a real wall
status: untested
priority: 2
area: games
gear: [projector, controller, webcam, stereo-or-surround]
session: party-multiplayer
todos: [room-games-play-on-the-wall]
added: 2026-12-18
last_tested: ""
---

Takes about an hour and a half for all five games at three difficulties, or 20 minutes for one
game. Two people are better than one. The games flash surfaces in colour (Cool Wall pulses
amber and red): warn anybody who minds flashing light. Do not look into the projector's lens
when you walk to a surface.

Nobody has seen these five games on a wall yet. They were written from their rules. This
sheet is where you say what they are really like.

## Setup

- A real room with three or more fitted surfaces: one large (to see whether a lit surface
  glares) and, after a scan, a shelf or ledge (for Mote Fetch).
- Two controllers. A webcam that sees the wall, for *Steer with the camera*. Speakers, and a
  Bluetooth speaker too if you have one (it plays late, which is what Beat Catch must cope
  with). A song added to the show's *Music* card.
- The projector's window open. Open **Interactive**: the **Game Mode** card is in the left rail.

## Steps to try

1. On the **Game Mode** card choose **Echo the Room** and start it. Set *Game difficulty* to
   *Chill*. Play once alone, then at *Normal* and *Arcade*, then once with two controllers as a
   relay. *See:* surfaces flash in order, each with its colour and note; the top line says
   whose turn it is. Can you read the words from across the room?
2. **Cool Wall**, alone and with two controllers, at each difficulty. *See:* surfaces heat from
   amber to red; a cool one is always reachable in time. Do the pulses glare on the large
   surface? Does the controller's light turn red with the heat?
3. **Paint the Room**, alone against the computer at each difficulty, then with two
   controllers. *See:* your colour spreads while you stay on a surface; the score at the top
   is in per cent. Is the brush a sensible size, and can you read the score?
4. **Beat Catch**, alone and with two controllers. Once with no song (it keeps its own beat),
   once with the song through the late speaker. *See:* notes fall and cross the gold bar. Do
   they cross it when you hear the beat?
5. **Mote Fetch**, alone and taking turns with two controllers. *See:* the ball's arc, how it
   bounces and rolls on your real ledges, and Mote hopping after it.
6. Tick *Steer with the camera* on the card. Play **Echo the Room** and **Mote Fetch** with a
   hand: hold it still on a surface for a second to press. Count the times it presses when
   you did not mean it, and the times it will not press.
7. Write it down straight away, while you remember:
   `python scripts/tryout.py fail room-games-play-on-the-wall --note "..."` (or `pass`).

## What good looks like

- The words on the top line and in the middle are readable from across the room at every
  moment; a large surface, lit or painted, does not wash the room out.
- Each difficulty feels fair and different from the other two.
- Beat Catch's notes cross the gold bar on the beat you hear, with no jump.
- A hand held still presses reliably, without making you stand like a statue and without
  pressing as it arrives.
- Each of the five was played once alone and once with two controllers.

## What a fail looks like, and what to note

- Words you cannot read, a surface that dazzles, a surge nobody could escape, notes that are
  early or late by ear, a hand that keeps resetting.
- Note for each: the game, the difficulty, how many played, what you saw in one sentence, and
  which way to change it (slower, dimmer, wider). A phone film helps most for Beat Catch.
  The newest log is in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Echo the Room with a hand near the gap between two surfaces: does a small shake break the
  one-second hold?
- Echo the Room when a turn starts with your hand already on a surface: it must not press
  until you move off and back on.
- Cool Wall in a room whose surfaces are far apart: is there still time to reach a cool one?
- Beat Catch: change the song in the middle of a round. Notes must keep falling smoothly.
- Mote Fetch: throw at a steep surface and between ledges; lose the ball and see the streak
  start again.
- Switch a controller off in the middle of a round: the game waits and says who is missing.
- `Escape` stops the game. **Blackout** blacks it out at once.

## Back to normal

- Press **Stop game** on the card (or `Escape`). Untick *Steer with the camera*. Switch the
  controllers off.

## Where this stands

- Open to-do: `room-games-play-on-the-wall`. It is done when each game was played once and
  what was seen is written down.
- For whoever changes the numbers afterwards: they are at the top of each game's file in
  `crates/lumap-core/src/arcade/`, and were these when this sheet was checked (2026-12-22).
  Change only what was really seen on the wall.
  - `echo.rs`: `HOLD = 1.0`, `BREATH = 0.9`, `pace` Chill `[0.65, 0.3]`, Normal `[0.45, 0.2]`, Arcade `[0.28, 0.12]`, `fill` via `Table::fill` (`0.22..=0.6`).
  - `cool.rs`: `SHOWN_BY = 0.4`, `REACTION = 0.5`, `STRIKE = 1.2`, `QUICKER = 0.94`, `[base, shortest, extra]` Chill `[4.6, 2.6, 0.0]`, Normal `[3.6, 1.8, 0.0]`, Arcade `[2.8, 1.2, 1.0]`.
  - `paint.rs`: `ROUND_SECONDS = 60.0`, `BRUSH = 0.045`, `SPREAD = 0.16`, `CLAIM = 0.6`, `PATIENCE = 3.0`, computer pace `0.35 / 0.55 / 0.85`, fill `0.75 * Table::fill`.
  - `beat.rs`: `FALL = 4.0`, `QUICK = 2.0`, `LEAST_GAP = 0.33`, `PULL = 6.0`; `reach / window` Chill `0.12 / 0.18`, Normal `0.09 / 0.14`, Arcade `0.07 / 0.1`.
  - `mote.rs`: `HOLD = 1.2`, `STILL = 0.03`, `GRAVITY = 1.6`, `OVER = 0.1`, `RUN = 0.8`, `HOP = 1.3`, `LOST = 1.4`, sway `[each, most]` Chill `[0.0, 0.0]`, Normal `[0.004, 0.05]`, Arcade `[0.008, 0.09]`.
