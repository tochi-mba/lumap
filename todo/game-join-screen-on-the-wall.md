---
id: game-join-screen-on-the-wall
title: A join screen on the wall: press any button and your colour, shape and name appear
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---
Split from 'everybody in'. Today a controller joins a running game by its first press, with no screen before it.

Wanted: choosing a game first shows who is in, drawn with the games' own canvas (a new file beside crates/lumap-core/src/arcade/night.rs, which wraps a game the same way): each player's shape, colour and number, 'press any button to join', and the code for phones in the corner when the phone remote runs. It starts when everybody in holds Cross, or the host presses Play. One pad alone: a press and a two second count, so playing alone costs no click. Names are the pad's from the controllers list, or the colour's.

Done when: a test joins three of four pads, the game starts with three, and one pad alone starts by itself.
