---
updated: 2026-12-21
related: [looks.md, library.md, corner-pin.md]
---
# Light round a closed door

Make a closed door or cupboard look as if there is a bright room behind it, with somebody in it.

The look *Somebody's in there* (in *Looks*, *Edges*) leaves the door's face black and lets warm
light leak out all round it: most at the gap along the floor, less up the sides and least over
the top, fading softly on the wall. About every quarter of a minute somebody walks past inside:
the shadows of two feet cross the gap, stop, and go on. With music there is a party in there:
the light pumps with the bass, flares on each beat and turns party colours every two seconds,
and many feet shuffle about. When the song stops it is one lamp again.

## Before you start

- The door has a surface of its own, with its corners on the door's real edges
  ([Corner pin](corner-pin.md)). The tighter they are, the more the light looks as if it comes
  through the gap.
- There is room on the wall round the door for the light to fall: the look reaches up to a
  third of the door's width past each side.

## Put it on the door

1. In **Design**, select the door's surface.
2. In the **Library**, filter *Looks* and press *Somebody's in there*.

lumap makes a second surface just behind the door, a little larger on every side, and puts the
light there. Its name is the door's with `-light-behind` after it, and it is drawn just before
the door. The door itself shows black, drawn over the light, so its face is never lit. It is one
step: one **Undo** takes the second surface away and gives the door back what it showed.

Moved the door's corners? Put the look on again: the light's surface grows again from where the
door is now, a side you turned off stays off, and nothing else changes. Putting it on the
light's own surface puts it round its door.

## When the projector does not reach every side

Often the beam ends above the floor, or a sofa stands in front of the door. lumap lights only
the sides it can: a side whose wall is outside the projector's picture, or in a shadow the room
scan saw, is turned off when you put the look on. Somebody still walks past: as they cross in front of
the lamp inside, a soft shadow moves along the top and down the side they are near, so even
with the floor gap off you see them go by. The door's surface panel lists **Sides of the light**, one switch for each
side; a side lumap turned off says why, and you can turn any side on or off yourself (a light
switch beside the door, say). If the projector reaches no side at all, the look is not put on
and the status line says to move the door's surface or the projector.

## Its settings

Select the light's surface (or its content) to set:

- *How far the light spills, in % of the door's width*: from `2` to `25`, `10` until you move
  it. Its address is `/source/look-somebodys-in-there/dial`, a number from 0 to 1 over that range.
- *Tint*: the lamp's colour, a warm yellow to start with. The party's colours are its own.
- *Animation speed*: how busy it is in there. At `2` somebody walks past twice as often.
- *Move with the music*: on to start with. Off, it is one lamp whatever plays.

Every door you put it on shares these settings, and one black.

## You should see

On the wall, a soft warm band round the door, brightest under it, and true black on the whole
door. If light shows on the door's face, its surface is not on the real door: move the corners
and put the look on again.
