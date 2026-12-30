---
updated: 2026-12-22
related: [bezier-mesh.md, ../rig/alignment.md]
---
# Corner pin

Drag four corners until the picture fits the wall.

A projector that does not face the wall straight on throws a slanted picture, wider at one end. That
slant is called **keystone**. You do not need the projector's own keystone setting to fix it: leave
that at zero and pull the corners of the surface instead.

## Fit a surface to the wall

**Before you start:** a [surface](surfaces.md) on a projector whose window is open, so that you see it
on the wall.

1. Click the surface on the canvas. Its corners and sides get handles.
2. Drag each corner onto the real corner. It moves as far as your pointer does and never jumps to it.
3. Press the arrow keys for the last bit. The canvas shows where the point is, in projector pixels.
4. Press `L` to lock the surface, so that nothing nudges it.

**You should see:** the picture end where the real thing ends, with straight lines straight.

**If it goes wrong:**

- There are no handles: the surface is locked. Press `L` again.
- A corner catches on the wrong line: hold `Alt` while you drag.
- The picture looks squeezed: choose another [Picture shape](surfaces.md#picture-shape).

## Move a side or all of it

- **A side.** A chosen surface has a short bar in the middle of each side. Drag it, and the side moves
  straight out or in with both its corners. Hold `Alt` to move it any way you like.
- **A side with no bar.** It is too short on the screen. Zoom in, or press `Tab`: it goes round the
  four corners and then the four sides, and the arrow keys move the one you are on.
- **All of it.** Drag inside the surface, or hold `Shift` and drag.
- **Let go.** `Escape` lets go of the surface.

The arrow keys move by one projector pixel. With `Shift` it is ten, with `Alt` a tenth. All the keys
are in [The canvas](canvas.md#mouse-and-keys).

## Catch on edges

With *Snap* on (`S`), a surface you drag catches on:

- the edges and the centre of the picture
- the grid, while it shows (`G`)
- other surfaces
- the real edges a scan found (corners and sides only)

The line that holds it shows while you drag. Drag on a little to leave it. A surface that is
already resting on a line lets go at once when you drag it, so you can move it by a pixel or two
without holding `Alt`; the line pulls again only after the surface has moved away from it.

## Look closer while you drag

While you drag a corner or a side on the canvas, a round glass beside the pointer shows the place
about six times larger, with the outline through it. With *Wall photo* on it shows the photo,
otherwise the picture on the canvas. *Magnifier* beside *Snap* turns it off. The projector windows
have none: there you look at the real edge.
