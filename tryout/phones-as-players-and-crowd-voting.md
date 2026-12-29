---
id: phones-as-players-and-crowd-voting
title: Phones as players (up to 8 seats), the crowd's vote and cheer, and the game kit's sound
status: untested
priority: 1
area: games
gear: [phone, projector, stereo-or-surround]
session: party-multiplayer
todos: [game-a-card-only-you-can-see, a-full-crowd-cannot-be-faked, sketch-and-votes-end-with-the-party]
added: 2026-12-18
last_tested: ""
---

Takes about 25 minutes, with two or more people and their phones. Games flash surfaces in
colour, and a cheer pulses the wall's edges about once a second: warn anybody who minds
flashing light.

## Setup

- The projector's window open on a room with fitted surfaces; speakers on.
- Two or more phones on the same Wi-Fi. In **Perform**, tab *Control*, card *Phone remote*,
  press *Start remote* and choose *Game pad* (or *Guest remote*) under *Who is this link for?*.
- Open **Interactive**: the **Game Mode** card is in the left rail.

## Steps to try

1. On the **Game Mode** card start **Light Chase**. Scan the code with Phone 1 and Phone 2.
   *See on each phone:* the game, and a **Play** button. Opening the page only watches.
2. Press **Play** on both. *See on each phone:* a band such as *You are Player 2* and *Your
   colour is blue*, and a pad to drag on. *See on the wall:* a ring in each phone's colour.
3. Drag on each pad. *See:* that phone's ring moves at once.
4. On Phone 1 (the first seat, the host) change *Difficulty* and press *Restart game*. Try the
   same on Phone 2. *See:* only the host's phone can.
5. On a third phone press **Watch**. *See:* *Watch and vote in the Crowd*. During the game a
   vote opens: two big buttons and the seconds left. Vote. *See on the wall:* a bar at the
   bottom that shows how the vote stands.
6. Press **Cheer** on the watching phone. *See:* a warm glow pulses round the wall's edges.
7. Press **Leave game** on Phone 2. *See:* its seat is free at once.

## What good looks like

- Each phone gets its own colour, the same on the phone and on the wall, and its ring moves
  with no lag you can feel.
- A vote with a tie, or with no votes at all, ends without stopping the game (*No votes yet --
  game decides*).
- The cheer's glow is easy to see and never covers the scores.
- Game sounds come from the side of the wall where things happen, and the music dips for the
  big moments.

## What a fail looks like, and what to note

- Two phones with one colour. A ring that lags or jumps. A guest who can restart the round.
- A vote that never closes.
- Note: how many phones, which browsers, a film of the wall with the phones in shot, and the
  newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Let a player's phone sleep in the middle of a round: after three seconds the game waits for
  it; after twenty its seat goes to whoever has waited longest.
- Fill every seat (eight), then join with one more phone: *Player seats are full -- you are in
  the Crowd*.
- Open the watch page in many tabs on one phone and vote in each (the open to-do
  `a-full-crowd-cannot-be-faked`).
- Pause the game on the computer for a few minutes: no phone loses its seat meanwhile.
- **Party's over** during a vote: the vote ends uncounted.

## Back to normal

- Press **Stop game** on the card. Press **Party's over** and **End the party** to send the
  phones home, and *Stop remote* if the remote was off before.

## Where this stands

- Not for this sheet: a game of your own made with the Unity or Godot kit, its `stage.json`,
  optional 16-bit greyscale `depth.png`, per-export-confirmed `room.jpg` (both now built in
  the **Complete Game Kit** dialog and unticked by default), and the sound messages on
  `/lumap/stage/audio/*`. That needs a game engine, not a sofa. See the guide, Developers,
  The game kit.
- Not built yet: a card dealt to one player's phone only (the guide says *planned*). To-do:
  `game-a-card-only-you-can-see`.
- The to-dos this sheet named when it was written (`phones-as-players`,
  `game-the-crowd-has-a-say`, `adaptive-room-game-kit`, `game-kit-spatial-audio`) are not in
  `todo/` now.
