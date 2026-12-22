---
updated: 2026-12-15
related: [surfaces.md, canvas.md]
---
# Align, lock and order

Line surfaces up, lock the finished ones and choose which is on top.

- **Align** menu: flip horizontal/vertical, rotate 90°, centre, match the
  source's aspect.
- **Lock** (`L`) hides the handles so a finished surface cannot be nudged by accident.
  **Duplicate** (Ctrl+D), **Up**, **Down**, **Front** and **Back** under *Layer order* change draw order, rename in the inspector,
  the *...* on a row of the tree, or a right-click there or on the canvas, for the same actions. The bar beside a selected
  surface has *Lock*, *Duplicate* and *More* (flip, rotate, fill the whole picture, bring to
  front, send to back). *Bend it* and *Delete* are in the surface's inspector.

## Several at once

Select several surfaces with `Shift` and a click. *Align all* in the inspector then flips, turns, centres or fits
every one of them in one step. *Fit all to scan* beside it lines them all up with what the scan saw
(the ways are those of [*Fit to scan*](whole-room.md#map-with-the-wall)). It says how many moved, how
many fitted already, and which could not be fitted and why. One Undo takes all of it back.

A **group** keeps surfaces together in the Surfaces list, so you can lock or hide them as one:

- *New group from selection* (right-click a selected surface), or *Group selected surfaces* in the
  command palette, makes one.
- *Move to group* puts a surface into another group.
- *Ungroup* (right-click the group) takes the group away and leaves the surfaces where they are.

## The short names

Most buttons of the *More* menu beside a selected surface have one word. Point at one for the rest:

| Button | What it does |
|---|---|
| *Flip* | *Mirror left and right* |
| *Rotate* | *A quarter turn* |
| *Front* | *Bring in front of every other surface* |
| *Back* | *Send behind every other surface* |
