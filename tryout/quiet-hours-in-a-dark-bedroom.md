---
id: quiet-hours-in-a-dark-bedroom
title: Quiet hours in a dark bedroom
status: untested
priority: 2
area: ambient
gear: [projector, phone]
session: overnight-ambient
todos: [night-defaults-dim-and-wind-down-ends]
added: 2026-12-22
last_tested: ""
---

Takes about 20 minutes at night, then a look at 7:00 in the morning. Best with somebody in
bed to say what they noticed. Do not look into the projector's lens.

## Setup

- A dark bedroom with a dim ambient scene on the wall, after 23:00. (Or, in **Ambient** on
  the **Evening wind-down** card, set *Quiet from* to a time that has passed.)
- An automation that flashes a wall and shows a message for a doorbell notification
  (**Ambient**, right rail, **Automations**).
- The phone remote open on a phone, and a controller with a light on the bedside table.

## Steps to try

1. Look under the room's switch on the *Ambient scene* card. *See:* a line that says until
   when it is quiet.
2. Make the automation run (its *Try it*, or send the notification). *See on the wall:* a
   glow about as bright as the wall already is, not a white flash. *See on screen:* the rule's
   line ends *held to a glow: quiet until 7:00*.
3. Make the scene black (*Off*, or a black piece) and run it again. *See:* a faint glow only.
4. From the phone send a white photo to a wall (**Room**, **Send a photo**). Then play a sound
   from **Sounds**. *See:* the photo dimmed to the wall's brightness. *Hear:* nothing.
5. Press **Lift it for tonight** beside the line. Run the automation again. *See:* the full
   flash. Press **Quiet again**.
6. On the **Focus / Do Not Disturb** card type the doorbell's app under *Safety alert
   sources*. Run it once more. *See:* it comes as it is, at full brightness.
7. Leave everything on until 7:00. *See:* the light comes back over about a minute, and the
   line gives the number of things you missed, with **Got it**.

## What good looks like

- Nothing lights the room so much that somebody asleep would stir, and somebody awake still
  notices it.
- The line under the switch always says until when it is quiet and what was held last.
- At 7:00 nothing on the wall jumps in brightness.

## What a fail looks like, and what to note

- A white flash, a sound, a buzz or a voice in the quiet hours.
- A safety alert that was held. A wall that jumps at 7:00.
- Note: the time, a phone photo of the wall at the moment (no flash on the phone), the line
  under the switch word for word, what the person in bed said, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- A light scene on the wall: the held flash is then as bright as the picture, not a dark
  patch in it.
- The controller on the bedside table: its light is dim and steady, and it does not buzz.
- *Let through*: choose the doorbell there instead of listing it as a safety alert.
- Start a show during the quiet hours: nothing is held while it runs.
- Press **Blackout**, then send a safety alert: the wall stays black.

## Back to normal

- Set *Quiet from* and *Quiet to* back to 23:00 and 7:00. Take the doorbell out of *Safety
  alert sources* if it does not belong there. Press **Got it**.

## Where this stands

- The to-do this sheet named when it was written, `night-gate-and-quiet-hours`, is not in
  `todo/` now; the feature is in the app. Open to-do near it:
  `night-defaults-dim-and-wind-down-ends` (one set of night hours).
