---
id: pass-it-on-round-the-room
title: Pass it on - hand one ticking controller round a ring of people
status: untested
priority: 2
area: games
gear: [projector, controller, stereo-or-surround]
session: party-multiplayer
todos: [game-lamp-games]
added: 2026-12-22
last_tested: ""
---

Takes about 10 minutes and at least three people. The game is meant never to flash. If it does,
that is a fail: stop with `Escape`.

## Setup

- A room with a few fitted surfaces, the projector's window open, speakers on.
- One controller. One with a light bar shows more; try one without too if you have it.

## Steps to try

1. **Interactive**, **Game Mode** card, **Play Pass it on**. Push the stick left and right.
   *See:* the number at the top goes up and down by one, and so do the shapes in the ring.
2. Stand in a ring and press Cross (A). *See:* the first player's colour round every surface and on
   the controller's light. *Hear and feel:* a tick, then quicker ticks.
3. Hand it on. Whoever gets it presses. *See:* the wall and the controller turn their colour.
4. Hold it until the bang. *See:* a slow glow, "IS OUT", and that shape shrinks away. Then the wall
   names who is next and asks for a press. Wait ten seconds: *hear* nothing. Hand it over; that person
   presses, the wall still names them, and it ticks again.
5. Press **Restart game** and **Start round** in turn as fast as you can. *See:* the words change
   about once a second, and never flicker.
6. Play until one is left. Play again at *Chill* and *Arcade*.

## What good looks like

- Everybody always knows who has it, also with their back to the wall.
- The bang startles by its sound and its buzz, and the light never does.
- After a bang nobody has to hurry, and the wall names the person who has the controller.

## What a fail looks like, and what to note

- A press that did not count or counted twice, a tick you cannot feel, a round too long or too short.
- Note the difficulty, how many played, and which way to change it. The numbers are at the top of
  `crates/lumap-core/src/arcade/pass_it_on.rs`.

## Edge cases to poke

- Two people hold on to it and both press: only one may get it.
- Switch the controller off in the middle of a round: the game waits.
- **Blackout** in the middle of a round: the wall is black at once.

## Back to normal

- Press **Stop game** on the card (or `Escape`).

## Where this stands

- `Pass it on` is built and wired into the **Game Mode** list (`GameKind::PassItOn` in
  `crates/lumap-core/src/arcade/games.rs`), ready to try on a real ring of players and a
  controller.
- The other two lamp games are still open on to-do `game-lamp-games`.
