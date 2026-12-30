---
id: bedside-dock-winddown-focus-and-pins
title: The bedside screen, Evening wind-down, Focus, wall buttons, wall notes, and Home Assistant
status: untested
priority: 2
area: ambient
gear: [projector, phone, home-assistant]
session: overnight-ambient
todos: [night-path-light-where-you-walk, sound-the-dead-pin-chime-box-goes, night-defaults-dim-and-wind-down-ends]
added: 2026-12-18
last_tested: ""
---

Takes about 40 minutes in the evening, in a dark bedroom. Step 8 needs a Home Assistant on
your network: skip it without one. Do not look into the projector's lens.

## Setup

- The projector on in a dark bedroom, with an ambient scene on the wall and no show running.
- The phone remote open on a bedside phone as a *Full remote* or *Room remote* (an OLED
  screen shows the black page best).
- For step 8: a Home Assistant, its address and a long-lived token.

## Steps to try

1. On the phone open the **Room** tab and press **Open the bedside screen**. *See:* a black
   page with amber words: a clock and four large buttons, **Good night**, **Mute the room**,
   **Path Light** and **Blackout**.
2. Leave it untouched for 20 seconds. *See:* it dims itself to the clock and four names.
   Touch it once. *See:* it wakes, and that touch pressed nothing.
3. Brush **Blackout** once. *See:* *Hold it, or tap twice*, and the wall is not black. Hold
   it. *See:* the wall goes black. Hold again to end it.
4. Press **Path Light**. *See on the wall:* a dim warm glow for 60 seconds, then gone.
5. Press **Good night**. *See:* the walls go warm and dim. On the computer, in **Ambient**,
   the **Evening wind-down** card is on. Move *Max brightness ceiling* there. *See:* nothing
   on the wall is brighter than that.
6. In **Ambient** turn on **Focus / Do Not Disturb** (or **Focus mode** on the phone: **Room**,
   *More*, **More for the scene**). Send yourself a notification. *See:* a quiet dot in a
   corner instead of a banner; no chime, no voice. **Clear quiet alert** clears the dot.
7. On the phone: **Room**, *More*, **Put something up**, **Wall notes**. Type a note, press
   **Pin**. *See:* the note on a wall and in the list on the phone. On the computer, in
   **Ambient**, turn on **Wall controls & menus**, open *Wall Buttons*, press *+ Add wall
   button* and put it by the bed. Press it from the phone's pointer. *See:* it acts once.
8. In **Perform**, tab *Control*, find *Home Assistant & outbound webhooks*. Press **+ Add
   Home Assistant**, type the address and token, press **Test connection**. *See:* it says
   whether it reached it.

## What good looks like

- The bedside page gives off almost no light in a dark room, answers a sleepy thumb, and a
  brush never blacks the room out.
- With **Evening wind-down** on, nothing on the wall pops white.
- A note shows the same on the wall and on the phone.
- A Home Assistant on your own network connects; an address out on the internet is refused.

## What a fail looks like, and what to note

- A bright page at night. A blackout from one brush. A white flash on the wall.
- A notification in full words on the wall while Focus is on.
- Note: a photo of the phone in the dark, of the wall, the page's words, and the newest log
  in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- As a webhook's address type `http://169.254.169.254/`: it must be refused, with the reason.
- Press a wall button twice quickly: it acts once.
- Start a show and press **Path Light**: *Not during a show*.
- Switch the laptop's Wi-Fi off and press a bedside button: the page says the press did not
  reach lumap, and never sends it later.
- Leave **Good night** on until morning: does it end? (The open to-do
  `night-defaults-dim-and-wind-down-ends`.)

## Back to normal

- Press **Good night** again to end it, **Focus / Do Not Disturb** off, remove the test note
  and the wall button, remove the Home Assistant entry if it was only a test, **Back to the
  remote** on the phone.

## Where this stands

- Not built yet on the bedside screen: choosing which floor or doorway surfaces the Path Light
  lights (the guide says *planned*). To-do:
  `night-path-light-where-you-walk`.
- A wall note with a timer rings a bowl once when it is due, and waits until morning during
  quiet hours or while the room is asleep (`crates/lumap-session/src/state/room_audio.rs`). The
  tick box *Memory-pin countdown chime* still sits in `piece_audio.rs` and does not turn it off
  (to-do `sound-the-dead-pin-chime-box-goes`).
- The six to-dos this sheet named when it was written are not in `todo/` now; the features are
  in the app. Open: `night-defaults-dim-and-wind-down-ends`.
