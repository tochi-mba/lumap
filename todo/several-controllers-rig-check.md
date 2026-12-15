---
id: several-controllers-rig-check
title: Rig check: three or more real controllers, some of them lamps
status: open
priority: 2
area: game
files: [crates/lumap-sources/src/live_input/gamepad/sony.rs, crates/lumap-sources/src/live_input/gamepad/helper.rs, crates/lumap-session/src/scan/beacon.rs, crates/lumap-session/src/state/game_players.rs]
depends: []
added: 2026-12-15
---
Several controllers, lamps and the game that waits for a lost player were built and tested with
made-up controllers only. Nothing was tried on a real one. It needs somebody with three or more
controllers (two PlayStation ones among them, and an Xbox one if there is one), the projector and
the camera, a scanned room and about half an hour.

1. Close DS4Windows. Switch on three controllers, one after another, by Bluetooth. Each gets one
   card under Controllers and roles, in the order they were switched on. Press a button on each:
   only its own card says Pressed. Identify buzzes and blinks that one while the others go dark.
2. Press Use as a lamp on two. Stand them in view of the camera, half a metre apart, and press
   Locate all lamps. Write down for each: found or not, how long it took, and how far the mark on
   the wall picture is from the controller. Then 10 cm apart.
3. While it looks for them: Cancel once, and once switch a lamp off. All lights must come back.
4. Switch all off, and on again in another order. The two lamps are lamps, in their places.
5. Pick one lamp up and put it on its side. Its card says that it was moved. Press Locate again.
6. Play Light Chase with two controllers. Pull the battery or hold the PS button of one for ten
   seconds. The wall says who is missing (how long until it does?), and the game goes on three
   seconds after it is back. Again, and hold Cross on the other: it goes on without.
7. Start DS4Windows with its UDP server on, then off, then close it, with a lamp lit. No
   controller is listed twice for longer than three presses, and the lamp keeps its place.
8. Plug one that is on Bluetooth into USB. One card, one seat.
9. An Xbox controller as a lamp: Place it by hand. Switch two Xbox ones off and on in the other
   order: the card asks Is this still ... and No swaps them.
10. As many controllers as there are, at once. Write down how many Bluetooth keeps up with
    (docs/controllers.md says that this was not measured) and whether lights and buzzes lag.
11. Close lumap with a lamp lit: no light stays on or off for good.

Done when each line is marked with what happened, the faults are fixed or are tasks of their own,
and docs/controllers.md says how many were tried.
