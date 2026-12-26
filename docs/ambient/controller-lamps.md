---
updated: 2026-12-22
related: [room-lamp.md, ../rig/controllers.md, ../design/room-effects.md]
---
# Controllers as lamps

Stand any number of controllers in the room as lamps, and tell lumap where each one is.

A lamp glows with the room's colour and lights the wall round it. You can have as many as you have
controllers, and go on playing with the others.

## Make a controller a lamp

1. Press *Use as a lamp* on the card of each controller that stands in the room. The cards are in
   the Interactive workspace, under **Controllers and roles**. A lamp never becomes a player,
   whatever leans on its buttons, until you press *Play with it*.
2. Tell lumap where each lamp stands, in one of the two ways below. Until then a lamp glows, and
   nothing is drawn round it on the wall.

## Point it at its place

You need no camera for this, only a controller with motion sensors: a DualSense or a DualShock 4.

1. Press *Place it* on the lamp's card. A ring in the lamp's colour appears on the canvas, and on the
   wall when its projector is open. The lamp lights up in the same colour.
2. Point the controller at the spot where it will stand. The ring follows. If the ring is not where
   you point, point at the middle of the picture and press *Recentre*, or press one of the
   controller's sticks in.
3. Pull the trigger. The controller taps in your hand and the ring fills: that is its place.
4. Stand the controller there.

*Place the lamps*, over the cards, does this for one lamp after another. The one that lights up is the
one to pick up. `Escape` or *Stop placing* ends it, and the lamps you placed keep their places.

**No motion sensors, or not switched on?** An Xbox controller cannot point. Press *Place it* all the
same, then drag the ring to the spot on the canvas, or click the spot.

**Several projectors:** the ring is on the projector whose picture the canvas shows.

*Place it* waits while a show runs, and a show that starts ends it. The ring is never on the wall
during a show.

## Let the camera find it

1. Stand the lamps where the camera sees their lights.
2. Press *Locate all lamps* (*Locate the lamp* with one). Every light goes dark, then each lamp is
   lit white by itself for about a second while the camera finds it. Two lamps close together are
   told apart this way.

Your colours come back afterwards, also when you cancel, when one is not found, when one is
unplugged half way and when lumap closes.

A place the camera found takes over from one you gave by hand.

## Steer the light with a lamp in your hand

A lamp with no place follows you. Hold its trigger and point it at the wall: the effects that play
round a lamp, such as *Perching fireflies*, come to where you point. They leave when you let go. This
works during a show too. A lamp that has a place stays where it is, whatever you pull.

## Clear or change a place

Right-click the lamp's card and choose *Clear place*, or press it under *More*. *Place it* gives a new
place at any time. Undo takes back either one in one step.

When you pick a lamp up and carry it off, its card says *Moved: place it again*. lumap feels that
through the motion sensors, so an Xbox controller never says it. Music, a knock on the shelf or
somebody walking past does not count.

## What each lamp keeps

Each lamp has a place of its own, kept with the show. The next day they are lamps in their places as
soon as they are switched on, in any order; the card of an Xbox controller asks first whether it is
still the same one. Every room effect that lights the wall round the
controller does it for every lamp, and *Tesla arcs* buzz only the lamp they strike. The
[Light Bridge](room-lamp.md#light-bridge) lights all lamps in step.

Under *More* a lamp can have its own colour (untick *Glow with the room's colour*) and brightness.
Switch off *Buzz when an arc strikes it* for one that might shake itself off its shelf. Cues remember each
lamp's colour, brightness and whether it follows the room's colour, and fade them along with GO; where a
lamp stands and which controller it is never belong to a cue. A cue saved before a lamp was added leaves it
alone, a removed lamp is skipped quietly, and a lamp that is switched off takes the cue's value when it
comes back.

Deleting a surface leaves a lamp where it stands. Deleting its projector forgets the place, and so
does deleting the scan it was located with. A controller that has a place and was never made a lamp
is one you hold: its place is forgotten when the show is opened again. Make it a lamp to keep it.

Lamps and their places hold still while a show runs. You can change them again when it stops.

## What the cards say

| What you see | What it means | What to do |
| --- | --- | --- |
| *Found by the camera* | The camera saw its light there. | Nothing. |
| *Placed by you* | You gave it that place. | Stand it there, if it is still in your hand. |
| *Following where you point* | It has no place, and its trigger is held or it is being placed. | *Place it* to keep it in one spot. |
| *Not placed yet* | Nothing on the wall knows where it stands. | *Place it*, or *Locate* to let the camera find it. |
| *Moved: place it again* | It was carried off or tipped over. | *Place it*, or *Locate again*. |
| *The camera did not see* its light | It points away from the camera, or something is in front of it. | Turn its light bar toward the camera and press *Locate*, or *Place it*. |
| *Is this still Shelf?* | Windows does not say which Xbox controller is which. | *Yes*, or *No, it is Pad 2*, which swaps the two. |
| *lumap cannot reach a light on it* | An Xbox controller has no light, and another app may be holding a PlayStation one. | *Place it*, then drag the ring to where it stands. |
| It is outside every projector's light | The camera saw it where no projector reaches. | Nothing, or move it: it glows, and nothing is drawn round it. |
| *Battery low* | It may go out soon. | Plug it in. It keeps its place if it goes out. |
| *Not here now* | The show has a part for it and it is not switched on. | Switch it on, or *Forget it*. |

## Lamps from other apps

Each lamp has a number, under *More* on its card. `/game/lamp/2/rgb` sets the colour of lamp 2, and
there are addresses for its brightness and its buzz: see
[OSC addresses](../reference/osc.md#game). `/lightbar/...` sets the room's colour, which every lamp
without a colour of its own follows. The lab locates lamps too: see [The lab](../developers/lab.md).
