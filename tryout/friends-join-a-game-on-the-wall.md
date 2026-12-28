---
id: friends-join-a-game-on-the-wall
title: Friends pick up controllers and phones, see themselves on the wall and start a game with nobody at the computer
status: untested
priority: 2
area: games
gear: [projector, controller, phone]
session: party-multiplayer
todos: [game-join-screen-on-the-wall]
added: 2026-12-22
last_tested: ""
---

## Setup

- Map three or more surfaces, a tall one and a small one among them. Switch on two or more controllers and the phone remote.
- Choose *Light Chase* under **Interactive -> Game Mode**, then leave the computer. Tell nobody what to do.
- Constants to judge, at the top of `arcade/join.rs`: `JOIN_HOLD = 0.8`, `STARTS_ALONE = 2.0`, `PRESS_COUNTS = 4.0`, `TOGETHER = 1.6`, `DIMS = 60.0`.

## Steps to try

1. One controller on: press a button. The game starts by itself about two seconds later.
2. Everybody presses, one after another. Each finds their colour, shape and number from three metres away.
3. Scan the code on the wall with a phone from where people sit, and press **Play**.
4. Hold Cross (A) together. The rings fill and the game starts.
5. Switch one controller off while the wall asks, then on again within five seconds.
6. Choose *Room Breaker* and press on the second controller only.

## What good looks like

- Friends get into the game without a word from the owner.
- The number and the shape alone tell who is who, for somebody who cannot tell the colours apart.
- The light on each controller has the colour of its player on the wall.
- A phone reads the code at the first try, and the code does not glare in a dark room.
- The moment the last one joins is felt in the hand and heard.

## Edge cases to poke

- A wall that is one tall door, and one that is one small shelf.
- Leave the question alone for more than a minute (it dims), and for two minutes in a running show (the show comes back).
- Join late, in the middle of a round.
