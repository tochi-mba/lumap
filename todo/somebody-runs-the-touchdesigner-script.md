---
id: somebody-runs-the-touchdesigner-script
title: Somebody with TouchDesigner runs the starter script
status: open
priority: 3
area: game
files: [examples/touchdesigner-starter/README.md]
depends: []
added: 2026-12-22
---
The script was written from TouchDesigner's documentation and has never been run in it. Run it, check the free licence's picture size and Spout, and correct the page.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## What is wanted

`examples/touchdesigner-starter/README.md` and the script beside it (`lumap_touchdesigner.py`) tell a TouchDesigner user how to send a picture to lumap's walls over Spout and read the room back. The page itself says "nobody at lumap has run it in TouchDesigner yet". Somebody with Windows, TouchDesigner (the free licence is enough) and lumap must run it. This cannot be done by an agent in a container: it is a person's task, or a try-out card in `tryout/`.

## Steps

1. Follow the README's four steps exactly as written, as a new person would. Write down every place where the words do not match what TouchDesigner or lumap shows (lumap's side: Interactive > Game Mode > For game developers > Export Complete Game Kit..., and the tick "Show a game's picture on the walls (Spout)").
2. Does the script run without an error in the 2025 build? Does the component `lumap` appear? Does `op('lumap/room')['beat']` give a number while music plays?
3. The free licence: is the picture really limited to 1280 x 1280, and does Spout out work with it?
4. Is the example picture on the wall, the right way up and in the right colours?

## Done looks like

The README and the guide page it links (`docs/developers/touchdesigner.md`, and its made HTML through `cargo xtask docs`) say what was found, with the date and the TouchDesigner build, and the sentence "nobody at lumap has run it" is gone. Faults in the script are fixed or are tasks. Add the script's file to `files:` when taken.

## UI/UX

The page is the UI. It must work for somebody who knows TouchDesigner and not lumap: each step names the exact menu and button, and says what they should see when it worked ("the example picture is on the wall"). For each likely failure, one line with the next step: nothing on the wall (is the Spout tick on? is Game Mode on?), a black picture, the wrong size.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
