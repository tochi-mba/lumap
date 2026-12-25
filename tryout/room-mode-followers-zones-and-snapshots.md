---
id: room-mode-followers-zones-and-snapshots
title: The room that follows you - followers, zone presets, saved Atmospheres, the Day strip, and automations that end
status: untested
priority: 1
area: ambient
gear: [projector, webcam, phone]
session: overnight-ambient
todos: [ambient-followers-lose-the-dead-wait]
added: 2026-12-18
last_tested: ""
---

Takes about 40 minutes, walking about the room. Do not look into the projector's lens when
you cross the beam.

## Setup

- A projector on a room with two or more fitted walls in different parts of the room (a desk
  wall and a bed wall), and the projector's window open.
- The webcam on and seeing the room, so that lumap knows where you are.
- An ambient scene with a film or a clock piece. Open **Ambient**.
- The phone remote open on your phone, for step 4.

## Steps to try

1. On the *Follower screens* card press **Add Follower** and choose what it shows under
   *Shows*. *See:* a pill, *Waiting for wall*, then *On <wall>*.
2. Walk from the desk to the bed. *See:* the piece fades over to the wall you are near, in
   under a second, with no black between. Turn on **Pin here**. *See:* *Pinned on <wall>*, and
   it stays when you walk away.
3. Under *Room zone presets* choose a preset. *See:* the followers snap to that zone's walls.
   Press **Return to follow-me**.
4. Arrange the walls as you like them. Under *Saved room Atmospheres* type an *Atmosphere
   name* (Work mode) and press **Save room as Atmosphere**. Change the room, save a second
   (Movie night). Recall each, from the computer and from the phone (**Room** tab: each
   saved one is a button with its name). *See:* *Crossfading 400 ms*, and the room changes softly.
5. Scroll to *Timing, style & daylight* and find the Day strip. *See:* 24 hours with sunrise
   and sunset marked, the day's parts, and the edges of wind-down and Sunrise Wake. Click on
   an hour. *See:* the room as it will be at that hour, and back to now when you let go.
6. On the right rail open **Automations**. Make a rule whose end is *After duration* (two
   minutes), and press **Try it**. *See:* the room changes, and two minutes later is as it was.
7. Close lumap and open it again. *See:* followers, Atmospheres and rules are all still there.

## What good looks like

- A follower moves once you have really moved, not for every step, and never leaves a black
  wall behind.
- An Atmosphere brings back the whole room, softly.
- Looking at an hour on the Day strip changes nothing for good.
- When two rules that end are on at once and the later one ends first, the earlier one's look
  comes back, and your own change by hand is not overwritten.

## What a fail looks like, and what to note

- A follower that flickers between two walls, a black flash, or a room that is different
  after a restart.
- A rule that never ends, or ends and leaves the room wrong.
- Note: where you stood, a film of the walls, the pills' words, the rule's last line in
  **Automations**, and the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- On the Day strip drag a span across midnight (23:00 to 02:00): it is drawn round the end
  and acts on both sides.
- Two rules with an end, both started with **Try it**; end the later one early (*Until
  event*, or *Revert when done*).
- A rule with *Catch up on start/wake* ticked, and one without: close lumap over the rule's
  time and open it five minutes late.
- Cover the camera: followers stay where they are and the pill says it is waiting.
- Delete an Atmosphere, then `Ctrl+Z`.

## Back to normal

- **Remove** the test follower, delete the two Atmospheres and the test rule (or `Ctrl+Z`).

## Where this stands

- *Stay before switching* under *Follower fine tuning* is shown, and nothing reads it. Do not
  judge it: it is being removed (to-do `ambient-followers-lose-the-dead-wait`), and a wait comes
  back with `pick-the-wall-you-are-looking-at`.
- This sheet used to say the settings are kept in `ambient-room.toml`; check only that they
  come back after a restart.
- The to-dos this sheet named when it was written (`follower-slots-and-zone-overrides`,
  `room-snapshots-save-and-recall-layouts`, `the-day-on-one-strip`,
  `automations-that-end-and-catch-up`) are not in `todo/` now; the features are in the app.
