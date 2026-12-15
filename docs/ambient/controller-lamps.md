---
updated: 2026-12-15
related: [room-lamp.md, ../rig/controllers.md, ../design/room-effects.md]
---
# Controllers as lamps

Stand any number of controllers in the room as lamps and let the camera find them.

A lamp glows with the room's colour and lights the wall round it. You can have as many as you have
controllers, and go on playing with the others.

## Make a controller a lamp

1. Press *Use as a lamp* on the card of each controller that stands in the room. The cards are in
   the Interactive workspace, under **Controllers and roles**. A lamp never becomes a player,
   whatever leans on its buttons, until you press *Play with it*.
2. Stand the lamps where the camera sees their lights.
3. Press *Locate all lamps* (*Locate the lamp* with one). Every light goes dark, then each lamp is
   lit white by itself for about a second while the camera finds it. Two lamps close together are
   told apart this way.

Your colours come back afterwards, also when you cancel, when one is not found, when one is
unplugged half way and when lumap closes.

## What each lamp keeps

Each lamp has a place of its own, kept with the show. The next day they are lamps in their places as
soon as they are switched on, in any order; the card of an Xbox controller asks first whether it is
still the same one. Every room effect that lights the wall round the
controller does it for every lamp, and an arc in the Tesla coil buzzes only the lamp it struck. The
[Light Bridge](room-lamp.md#light-bridge) lights all lamps in step.

Under *More* a lamp can have its own colour (untick *Glow with the room's colour*) and brightness.
Switch off *Buzz when an arc strikes it* for one that might shake itself off its shelf.

Deleting a surface leaves a lamp where it stands. Deleting its projector, or the scan it was located
with, forgets the place. A controller that was located and never made a lamp is one you hold: its
place is forgotten when the show is opened again. Make it a lamp to keep it.

Lamps and their places hold still while a show runs. You can change them again when it stops.

## What the cards say

| What you see | What it means | What to do |
| --- | --- | --- |
| *Not located yet* | Nothing on the wall knows where it stands. | *Locate* on its card, or *Locate all lamps*. |
| *It was moved since it was located* | It was carried off or tipped over. | *Locate again*, or *Place it by hand* for one without a light. |
| *The camera did not see* its light | It points away from the camera, or something is in front of it. | Turn its light bar toward the camera and press *Locate*, or *Place it by hand*. |
| *Is this still Shelf?* | Windows does not say which Xbox controller is which. | *Yes*, or *No, it is Pad 2*, which swaps the two. |
| *lumap cannot reach a light on it* | An Xbox controller has no light, and another app may be holding a PlayStation one. | *Place it by hand*, then click where it stands on the picture of the wall (`Escape` stops). |
| *Stands outside every projector's light* | The camera saw it where no projector reaches. | Nothing, or move it: it glows, and nothing is drawn round it. |
| *Battery low* | It may go out soon. | Plug it in. It keeps its place if it goes out. |
| *Not here now* | The show has a part for it and it is not switched on. | Switch it on, or *Forget it*. |

## Lamps from other apps

Each lamp has a number, under *More* on its card. `/game/lamp/2/rgb` sets the colour of lamp 2, and
there are addresses for its brightness and its buzz: see
[OSC addresses](../reference/osc.md#game). `/lightbar/...` sets the room's colour, which every lamp
without a colour of its own follows. The lab locates lamps too: see [The lab](../developers/lab.md).
