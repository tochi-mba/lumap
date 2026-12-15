---
id: game-launcher-screen
title: Interactive opens with the people, then the games as tiles with a moving picture
status: open
priority: 2
area: game
files: []
depends: []
added: 2026-12-15
---
Split from 'everybody in'. Today the Game card has seven equal tiles with no picture and no line that says who is here.

Wanted, in crates/lumap-app/src/editor/panels/steps/game.rs (it is long: put the new part in a file of its own): first a row of chips, one for each player, with colour, shape, name and battery, then the tiles. A tile has the game's own drawing run by a bot on this room's surfaces, twice a second and only while it is seen, the name, and how many can play ('1 to 8, in turns'). A tile that cannot be played says why on the tile ('Needs a camera and a scan'). Nobody here: 'Switch on a controller, scan the code with a phone, or use the arrows and Space'. One accent button, Play. While a game runs the same place has each player's chip with the score, then Pause, Next game and Stop; somebody away has a hollow chip that says so. Difficulty and sound, playing with a light, and the part for developers are folded. Two tiles in a row in a narrow window, then one. Every chip and tile has a spoken name.

Done when: UI tests find the chips and tiles by name at three widths, and a picture of the card was looked at.
