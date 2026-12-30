---
updated: 2026-12-22
related: [corner-pin.md, canvas.md]
---
# Curved surfaces

Bend a surface round a pillar or a curved wall.

A surface with straight sides cannot follow a curve. Bending turns it into a Bezier mesh: a net of
points you can pull one by one.

**Before you start:** a [surface](surfaces.md) whose four corners are already
[on the wall](corner-pin.md). It must not be locked.

1. Select the surface and open the inspector's *Transform* tab.
2. Under *Shape*, set the two numbers beside *Bend it*: how many patches across and how many down.
   Start small. Each patch adds points to place.
3. Press *Bend it*. The points show on the canvas.
4. Drag the points until the picture follows the curve.

**You should see:** straight lines in the picture that follow the real curve. A
[test pattern](../rig/test-patterns.md) with a grid makes it easy to judge.

**If it goes wrong:**

- There are too few points or too many: change the numbers under *Curve grid* and press *Apply patches*. The curve keeps its shape.
- The curve is a mess: *Flatten the curve* makes it flat again and keeps the points.
- You want straight sides after all: press *Back to four corners*.

## Move a whole edge

Each of the four edges has a bar in its middle, beside the points. Dragging it moves the whole edge
with every point on it and the points just behind them, so the edge keeps its curve. Sides, catching
and the magnifier work as they do in [Corner pin](corner-pin.md).
