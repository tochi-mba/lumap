---
updated: 2026-12-22
related: [surfaces.md, picking-surfaces.md]
---
# Masks and pins

Keep light off a part of a surface, and mark real spots by name.

A **mask** is a shape on a surface. There are two kinds: a *Cut-out* hides what is inside it, and a
*Window* shows only what is inside it.

## Keep light off something

**Before you start:** a [surface](surfaces.md) that fits the wall.

1. Select the surface and open the inspector's *Masks & Pins* tab.
2. Press *+ cut-out*. The shape shows on the canvas.
3. Drag its points round the thing that must stay dark.
4. Double-click an edge of the shape where you need one more point.
5. Set *Feather*, in percent, for a softer edge.

**You should see:** the thing stay dark on the wall, with the picture all round it.

**If it goes wrong:**

- The light is only on the thing, and the rest is dark: the shape is a window. Switch it to *Cut-out*.
- A point is in the way: click it and press `Delete`. A shape keeps at least three points.
- You cannot see the points: click the shape's row in the tab, or its edge on the canvas.

With a scan, lumap can draw the shape for you: see
[Pick surfaces from the scan](picking-surfaces.md).

## Automatic cut-outs from a scan

When mapping a room from a scan, lumap cuts holes in a parent wall for confident child surfaces
that sit inside it (such as a door panel or a TV) and for sharp dark interior obstacles detected on
a bright wall.

- On the wall's *Masks & Pins* tab, each linked cut reads **Cut out for: \<name\>** with **Remove
  this cut**. Removing it is one Undo.
- On the child's *Masks & Pins* tab, **When this is hidden:** chooses **the wall fills in**
  (default for flat panels on the wall) or **it stays dark** (default for objects standing in
  front).
- Hiding or deleting a linked child from the layers list or inspector honors that choice, and one
  Undo brings both back.
- When lumap is not sure a linked cut-out is a real object, the wall's *Masks & Pins* tab offers
  **It is only a shadow: fill the wall in**, which removes the uncertain surface and fills the wall
  back in (one Undo brings both back).
- If two unrelated surfaces overlapped when mapping, lumap shows **Two surfaces overlapped; lumap
  trimmed the one further back.** with **Show me** to select the trimmed surface.

## Mark a real spot

A **pin** marks a spot on the real wall, such as a light switch, and gives it a name. It stays with
its surface.

**Before you start:** a [scan](../rig/scan.md) of this projector, and a selected surface.

1. Open *Tools* above the canvas and choose *Pin a point*.
2. Click the spot on the canvas.
3. Type its name in the *Masks & Pins* tab.

A corner can be a pin too: right-click it and choose *Pin this corner*.

## What the right-click menus offer

| What you right-click | What the menu offers |
|---|---|
| The row of a shape, in the tab | *Turn into a window* or *Turn into a cut-out*, *Duplicate shape*, *Reset feather to 3%*, *Delete this shape* |
| A point of a shape, on the canvas | *Delete this cut-out point*, *Show only inside this cut-out* or *Hide inside this cut-out* |
| A pin's name, in the tab | *Jump to pin* (the canvas centres on it), *New pin name* with *Rename pin*, *Unpin* |
| A pin, on the canvas | *Remove this pin* |

## How it works

A mask is drawn as finely as its surface is on the projector, up to 2048 pixels a side, so slanted and
round edges stay crisp. While you drag a point it is drawn more coarsely, and it is sharp again when
you let go.
