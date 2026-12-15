---
id: game-keyboard-and-pads-apart
title: The keyboard and the first controller are two players when two play
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---
Split from 'everybody in'. Keys, the touchpad, a phone and the first controller are all merged into Player 1 (crates/lumap-session/src/state/game_input.rs), so two people with one controller and one keyboard cannot play against each other.

Wanted: from the second one on, each is a player of their own: the first to press is Player 1, the next that presses Player 2. One person who uses both stays one player until another press comes while the first is held or within a moment of it; say the rule in docs/interactive/room-games.md. Every way of steering moves at one speed, and pressing while pointing does not make the cursor jump in a game of two.

Done when: a test plays Light Chase with keys against one pad and both have a score of their own.
