---
updated: 2026-12-22
related: [../rig/scan.md, masks-and-pins.md]
---
# Pick surfaces from the scan

Make a surface by clicking a real thing in the photo of the room.

## Picking surfaces from the scan

All of these are in Design, the toolbar's *Tools* menu, and need a scan of the projector you are on.

**Find surfaces.** The scan looks for flat areas in the room. *Find surfaces* (with the count in
brackets) shows them as dashed outlines, and a strip in the canvas corner says how many areas
were found. *Use these*, with the number that are on, makes a named surface on each, all in one undo
step. Click an outline to leave it out (it turns grey) and again to use it; *More* on the strip has
the same switches for the keyboard, and *Combine into one surface*, which makes one surface round
them all. Places too shallow or too thin to map start off, with the reason on them, and a place your
show has a surface on is not made twice. *Hide this bar* puts the strip away. *Keep light off depth edges* (on by default) pulls in the sides that run along a step
back in the room, so light meant for an object does not spill onto the wall behind it.
*Found surfaces* in *Overlays* shows the same outlines.

**Pick Surface.** Click any object in the wall photo and lumap outlines the patch of similar
colour around the click. *Tolerance* sets how alike the colours must be; *Edge trim* pulls the
outline in or pushes it out by a few pixels. Then *Make a surface*, or, with a surface selected,
*Cut it out of* that surface (light stays off the object). *Done* or Esc leaves the tool.

**Round things, L shapes and ragged outlines.** A place with four clear corners is pinned to them.
Any other shape gets a true rectangle on the wall, door or table it is on, level as the room is
level, and the outline is kept as its *Window*, so light still ends at the object's edge. A
picture on it is not squeezed however slanted the wall is: a round clock gets a square, and a
circle drawn on it is round. The four corner handles are that rectangle's corners, so on a slanted
wall they can lie a little outside the object, or outside the picture. *Combine into one surface*
makes the same kind of true rectangle round all the places when nearly all of them are on one wall.
On several walls it makes a plain upright box, and says so.

lumap tells how a wall leans from long straight edges on it: a skirting board, a shelf, a door
frame. Where it sees too few, or there is no scan, the shape is a guess, and the *Transform* tab
says so. Drag the corners until a picture on it looks right, and the note goes away. Surfaces you
already have are not changed; to get the new shape, delete one and pick the object again.

**Pin a point** and **Even out bright and pale** are in the same menu: a pin marks a spot of the real
wall (a light switch, a frame corner) on the selected surface and gives it a name, so content can
be aimed at it; *Even out bright and pale* brings pale surfaces down so they do not glare
beside dark ones, from how much light each sent back in the scan.

**What can go wrong.** Pick Surface works on colour, not depth: a white box on a white wall
leaks into the wall. Lower *Tolerance*, click nearer the middle of the object, or draw the
surface by hand. Find surfaces finds flat areas only; a bowl or a curtain will not appear.
