---
updated: 2026-12-15
related: [controller-lamps.md, ../rig/controllers.md, atmospheres.md]
---
# The room lamp

Let a controller's light bar glow with the room.

The **Room Lamp** panel is in the right rail of the Ambient workspace. It lights every
controller you use as a lamp in the colours of the room, so some PlayStation controllers can stand
on shelves as lamps while others are for playing. To make a controller a lamp and tell lumap where
it stands, see [Controllers as lamps](controller-lamps.md). With no lamp chosen, Player 1's
controller is the lamp.

When several things want the light at once, the first of these wins: a blackout, a notification, a
game, *Lamp off*, a shade you hold by hand, the ambient scene, then the show's cue.

## Breathing and flashes

An atmosphere sets the room lamp's ambient shade, how it follows the day and its effect
(the first four hold their shade steady), so choosing one after another leaves no effect of
the last behind. The controller can also be sent the gentle rumbles by name over OSC:
`/game/rumble breath_in`, `breath_out` and `milestone` (two soft taps).

The lamp's *Paced breath* follows the *Breath pacer* on the wall when there is one (in an
ambient piece or on a surface): its rhythm (box, 4-7-8 or coherent) and its clock, so the
petal, the lamp and the breath rumble turn together; with no pacer on the wall it keeps its
own 5.5 s in and 5.5 s out. A *Status tiles* badge that turns to something that needs eyes
(open, alert, leak, offline and the like) flashes the room lamp once, briefly, never during
a blackout and never over a notification already flashing.
