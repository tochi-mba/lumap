---
updated: 2026-12-22
related: [day-parts.md, sound.md, ../design/clocks.md]
---
# Pieces and the room canvas

Put a clock, a look or a picture on one surface of the scene.

**Pieces sit on mapped surfaces.** *Add to ambient* puts one piece (a clock with hands or
digits, a look, any content of the show) on a surface. The piece borrows that surface's
shape, cut-outs and level, so re-mapping the surface moves its piece with it. Adding or
removing a piece never touches the others. *Use what is on the wall* makes a piece of
every surface that is lit now. *Clear ambient* takes every piece out; undo brings them back.

## The room canvas

Under the switch is the room as one projector sees it, its surfaces
outlined and the pieces on them. A click picks the piece under it, never the show's surface
beneath (on the main canvas too, while the Ambient workspace is open). Drag a picked piece
that keeps to a part of its surface to move it. Drag a chip onto the room: a clock or a bar
becomes a new piece in a free, sharp part of the surface it lands on; a look replaces what
the piece there shows; a sound is given to the piece there. A click on a chip drops it in
the middle of the picked piece's surface. Right-click a piece, on the canvas or on its card
under *Pieces on your wall*, for *Preview piece now* (the scene on the wall, the piece
picked), *Edit piece...* (it opens in the inspector), *Duplicate piece*, *Turn piece off* (or
on) and *Remove from ambient*, one undo step each. Right-click a Controller Lamp tile of the
Room Lamp for shade presets (*Warm 2700K*, *Cool Daylight*, *Neon Cyan*), *Sync with scene*
(Follow Show again), *Test rumble + flash* and *Turn the lamp off*.

## The piece inspector

The picked piece opens under the canvas: *Piece visible*, *Piece
backdrop*, *Piece blend*, *Piece picture shape*, *Bring forward* and *Send back* (its place in the stack), *Whole
surface* for a piece in a part of one, *Piece sound* (silent, a built-in sound, or its own
file), *From here...* (where along the wall [the sound comes from](sound.md), and how far away), a strip of the 24 hours where several parts of the day are picked at once (*All day*
clears them), and its *Layers*: looks over it, each shown or hidden, with its own strength,
blend and place. *Add layer* lays one more look over the piece.

With the sound of a piece chosen, *Level* is how loud it is and *Near to far* how far away it seems:
bright and close at one end, quiet and muffled, as from down a hallway, at the other. *Preview* plays
it once. *Hear the ambient sounds* (`M`) turns the sound of every piece on or off.

## Easy to see, by day and by night

Three things on the Ambient card:

- *Adapt to room light* makes the pieces bolder in a bright room, and dimmer and warmer in a dark
  one. lumap knows how bright the room is from the camera, while the projectors are black, or from
  the light sensor of a phone on the [phone remote](../interactive/phone-remote.md). It is off until
  you tick it.
- *Check legibility* looks for pieces that spill past their surface, words too small or too blurred
  to read, and light smeared over a ledge.
- *Hold it off* keeps the ambient scene off the wall, even when the room is quiet.

## Time and deleted things

A clock shows the computer's local time and follows summer time. A piece whose surface or
content was deleted goes with it, in the same undo step.
