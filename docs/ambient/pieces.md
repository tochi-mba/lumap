---
updated: 2026-12-22
related: [day-parts.md, sound.md, ../design/clocks.md]
---
# Pieces and the room canvas

Put a clock, a look or a picture on one surface of the scene.

A **piece** is one thing on one mapped surface: a clock, a look, or anything in your show. It takes the
surface's shape, so if you map the surface again its piece moves with it.

**Before you start:** you need at least one [mapped surface](../design/surfaces.md).

## Add a piece

1. In the **Ambient** workspace, find **Pieces on your wall**.
2. Choose the wall in *Ambient surface* and what goes on it in *Ambient content*.
3. Press *Add to ambient*.

You should see a card for the new piece, and the piece in the room picture above. The other pieces stay as
they were.

Two quicker ways: **Use what is on the wall** makes a piece of every surface that is lit now, and
**Clear ambient** takes every piece out. Undo brings them back.

Each card has the piece's brightness, the part of the day it shows in (*All day* at first), and three
buttons. **Customize** opens its style, backdrop and sound. **Settings** opens what it shows, in the right
panel. **Remove** takes it out.

## The room canvas

**Your room**, above the cards, is the room as one projector sees it, with your surfaces outlined.

- **To pick a piece:** click it.
- **To move it:** drag it, if it takes up only part of its surface.
- **To add one:** drag a chip from under the picture onto a wall. A clock or a bar becomes a new piece. A
  look replaces what the piece there shows. A sound is given to the piece there.
- **For more:** right-click the piece. You get *Preview piece now*, *Edit piece...*, *Duplicate piece*, *Turn piece off*
  and *Remove from ambient*.

## The piece inspector

The piece you picked opens under the room picture.

| Control | What it does |
|---|---|
| *Piece visible* | Shows or hides it |
| *Piece backdrop* | Puts it behind the others: it dims behind clocks and panels |
| *Piece blend* and *Piece picture shape* | How it mixes with what is under it, and how its picture fits |
| *Bring forward*, *Send back* | Its place in the stack |
| *Whole surface* | Makes a small piece fill its surface |
| *Piece sound* | Silent, a built-in sound or its own file |
| *From here...* | Where along the wall [the sound comes from](sound.md#put-a-sound-somewhere-by-hand), and how far away |
| The strip of 24 hours | The parts of the day it shows in. *All day* clears them |
| *Layers* | More looks over it. *Add layer* lays one on |

Press *Done* to close it. For a clock's tick and bells, see
[Clocks that tick and chime](room-behaviors.md#clocks-that-tick-and-chime).

## Easy to see, by day and by night

Two things under **Timing, style & daylight**:

- *Adapt to room light* makes the pieces bolder in a bright room, and dimmer and warmer in a dark one. lumap
  measures the room with the camera while the projectors are black, or with the light sensor of a phone on
  the [phone remote](../interactive/phone-remote.md). It is off until you tick it or put up an
  [atmosphere](atmospheres.md).
- *Check legibility* looks for pieces that spill past their surface, words too small or too blurred to
  read, and light smeared over a ledge.

## If it goes wrong

- **The piece is not on the wall:** check *Piece visible*, its part of the day, and the
  [room's switch](room-switch.md#the-switch).
- **A piece disappeared:** its surface or its content was deleted, and it went with it. Undo brings both back.
- **A clock is wrong:** it shows this computer's local time. Set the time in Windows.

## Related

- [Atmospheres](atmospheres.md)
- [Clock faces](../design/clocks.md)
- [Parts of the day](day-parts.md)
