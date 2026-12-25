---
updated: 2026-12-22
related: [controller-lamps.md, ../rig/controllers.md, atmospheres.md]
---
# The room lamp

Let the light on your game controller glow with the room.

The **Room Lamp** panel is in the right rail of the Ambient workspace. It lights every
controller you use as a lamp in the colours of the room, so some PlayStation controllers can stand
on shelves as lamps while others are for playing. To make a controller a lamp and tell lumap where
it stands, see [Controllers as lamps](controller-lamps.md). With no lamp chosen, Player 1's
controller is the lamp.

## What the controller light does

Under **Controller Lamp** in the panel, choose one of four:

| Choice | What the light does |
| --- | --- |
| *Follow Show* | It takes the colour of the show: what the cues, OSC or the *Shade* buttons give it. Tick *Hold my shade* to keep the shade you picked between shows as well. |
| *Ambient Glow* | It glows one calm shade while the ambient scene is up. A show's cues still take it over. |
| *Light Bridge* | Light travels between the wall and the controller. See [Light Bridge](#light-bridge). |
| *Lamp Off* | It stays dark, except for a flash from a game or a notification. |

Ambient Glow has two kinds. *Fixed shade* keeps one colour, which you choose beside it (*Amber shade*
and *Cool mist* are ready-made). *Solar Sun*
lets the colour walk through the day, from dawn to night, with today's real sunrise and sunset when
the scene [follows the real sun](day-parts.md#follow-the-real-sun).

Tick *Glow through shows* to keep the glow, or the Light Bridge, going while a show runs, instead of
giving the light to the cues.

*Lamp glow* sets how bright the light is, whatever gives it its colour. If you pick a shade while
something else has the lamp, lumap switches to Follow Show and holds that shade, so you see it at
once. The right-click menu of the choices calls that *Hold this shade (Follow Show, holding it)*.

## Light Bridge

Light leaves your wall, slides into your game controller, and comes back out onto the wall. A ball
of light crosses the wall to where the controller stands. The controller's own light takes over and
slowly changes colour. Then the light bursts back out and flies to another part of the wall. One
round takes 12 seconds, and it goes on for as long as the ambient scene is up. The room and the
thing on your shelf then feel like one piece.

**Before you start:** you need a controller with a light (the ones for a PlayStation 5 or a
PlayStation 4 have one), a [scan](../rig/scan.md) of the room, and an
[ambient scene](room-switch.md) that is up.

1. Stand the controller where a projector shines on it and the camera sees its light.
2. In the Ambient workspace, open **Room Lamp** and choose *Light Bridge*.
3. Press *Locate controller*. Its light turns white for about a second while the camera finds it.
   With no camera, press *Place the controller* and point it at the spot where it stands (see
   [Point it at its place](controller-lamps.md#point-it-at-its-place)).

You should see the two steps in the panel read *Controller OK* and *In the beam*, and the first ball
of light on the wall. If the first step says *Turn the controller on*, lumap sees no controller. If
the second says *Locate in beam*, it does not know yet where the controller stands.

The panel names each part of the round as it happens: *Approaching controller*,
*Entering controller*, *Inside controller* and *Launching to room*.

Until lumap knows where the controller stands, it glows one steady shade and nothing crosses the wall. If you move it, locate it again. With several controllers as
lamps, all of them go in step.

## Who gets the light

When several things want the light at once, the first of these wins: a blackout, a notification, a
game, *Lamp off*, a shade you hold by hand, the ambient scene, then the show's cue. Point at
*Priority* in the panel to read this order there. *Active owner* names the one that has the light
now.

## Breathing and flashes

An [atmosphere](atmospheres.md) sets how the lamp behaves: its shade, whether it follows the day, and whether it
breathes or flickers. Choosing another one leaves nothing of the last behind.

- **Breathing:** *Paced breath* follows the *Breath pacer* on the wall, so that the two turn together. With no pacer
  on the wall the lamp keeps its own slow breath, 5.5 seconds in and 5.5 out. Tick *Feel each breath* for a faint
  swell of the controller at each turn.
- **A flash for something that needs you:** tick *Flash on tile alerts*. When one of the *Status tiles* on the wall
  turns to a door left open, a leak or the like, the lamp flashes once. It never does during a blackout.

## Try the light and the motors by hand

*Fine tuning* is folded away at the end of the panel. It is for trying
things out: how strong each of the controller's two motors shakes, how fast, for how long, and how
the light flashes. The ready-made rumbles go up to *Max 100%*, both motors at full strength.

*React to game events* lets what happens in a game colour the light. Untick it and a game leaves the
light alone.

## If it goes wrong

- **The light is off:** read *Active owner*. A blackout, a game or *Lamp Off* may have it.
- **The light is dim:** raise *Lamp glow*, and see [Power and battery](power.md).
- **Your colour does not stay:** another app may be setting it. *Fine tuning* has a tip for DS4Windows.

## Related

- [Controllers as lamps](controller-lamps.md)
- [Controllers](../rig/controllers.md)
