---
updated: 2026-12-22
related: [../rig/scan.md, masks-and-pins.md]
---
# Pick surfaces from the scan

Make a surface by clicking a real thing in the photo of the room.

## Picking surfaces from the scan

Everything here is in Design, in the *Tools* menu above the canvas.

**Before you start:** a [scan](../rig/scan.md) of the projector you are on, and *Projector* under *View*.

## Use what the scan found

The scan finds flat faces directly from its light readings first (so a white box on a white wall is found as its own
face), then adds non-overlapping patches found by colour. When under 60 % of readings lie on flat planes, it falls back
to what it found by colour and suggests scanning again with less daylight.

1. Open *Tools* and choose *Find surfaces*. The number after it is how many there are. Each shows as a
   dashed outline.
2. Click an outline to leave it out. It turns grey. Click it again to use it.
3. Press *Use these* on the strip in the corner of the canvas. Its number is how many are on.

**You should see:** a surface with a name on each place you used. One Undo takes them all back.

- Places too shallow or too thin start off, with the reason on them.
- Up to 10 best non-overlapping surfaces are chosen up front; any extras sit under **More found (N)**
  on the scan finish sheet with plain-English reasons (*Too small to light*, *Too slanted*,
  *Almost the whole picture*, *Mostly the edge of the projector's light*).
- If a scan finds nothing worth lighting, it says *lumap found nothing worth lighting here.* with
  *Turn the room light down and scan again.* and **Draw a surface myself**.
- A place your show has a surface on already is not made twice.
- *More* on the strip has the same switches for the keyboard, and *Combine into one surface*, which
  makes one surface round them all.
- *Keep light off depth edges* is on at the start. It pulls in the sides that run along a step back in
  the room, so light for an object does not spill onto the wall behind it.
- *Hide this bar* puts the strip away. *Found surfaces* in *Overlays* shows the outlines again.

## Pick one thing

1. Open *Tools* and choose *Pick a thing in the photo*.
2. Click the thing. lumap outlines the patch of similar colour round the click.
3. Change *Tolerance* until the outline fits: it says how alike the colours must be. *Edge trim* pulls
   the outline in or pushes it out by a few pixels.
4. Press *Make a surface*. To keep light off the thing instead, press *Cut it out of*: it needs a
   selected surface, and names it.
5. Press *Done*, or `Escape`, to put the tool away.

**You should see:** the new surface, or the new cut-out, on the thing you clicked.

**If it goes wrong:**

- The outline leaks into the wall, as with a white box on a white wall: the tool goes by colour, not by
  depth. Lower *Tolerance*, or click nearer the middle of the thing.
- It still leaks: draw the surface by hand with *+ surface*.
- *Find surfaces* misses a bowl or a curtain: it finds flat areas only. Pick the thing in the photo.

## Round things and ragged outlines

Every scanned surface, including four-corner walls and panels, gets a true rectangle on the wall,
door or table it is on, level as the room is level. Its outline is kept as a *Window* whenever the
light stops at the object's edge or the projector clips a corner.

A picture on it is not squeezed, however slanted the wall is: a round clock gets a square, and a circle
drawn on it is round. The four corner handles are that rectangle's corners. On a slanted wall they can
lie a little outside the object, or outside the picture.

*Combine into one surface* makes the same kind of true rectangle round all the places when nearly all
of them are on one wall. On several walls it makes a plain upright box, and the status line says so.

lumap tells how a wall leans from long straight edges on it: a skirting board, a shelf, a door frame.
Where it sees too few, the shape is a guess, and the *Transform* tab says so. Drag the corners until a
picture on it looks right, and the note goes away.

Surfaces you already have are not changed automatically; older surfaces show **Remake it true**
in the surface inspector so you can straighten them onto their scanned wall plane in one click
(one Undo puts them back).

## The other tools

| In *Tools* | What it does |
|---|---|
| *Pin a point* | Marks a spot of the real wall on the selected surface and gives it a name: see [Masks and pins](masks-and-pins.md#mark-a-real-spot) |
| *Even out bright and pale* | Turns pale surfaces down so they do not glare beside dark ones, from how much light each sent back in the scan |
| *Mappings* | Your saved mappings of the room: see [Room spots](../rig/room-spots.md) |
