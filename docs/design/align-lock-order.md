---
updated: 2026-12-15
related: [surfaces.md, canvas.md]
---
# Align, lock and order

Line surfaces up, lock the finished ones and choose which is on top.

- **Align** menu: flip horizontal/vertical, rotate 90°, fit to output, centre, match the
  source's aspect.
- **Lock** (`L`) hides the handles so a finished surface cannot be nudged by accident.
  **Duplicate** (Ctrl+D), **Up**, **Down**, **Front** and **Back** under *Layer order* change draw order, rename in the inspector,
  right-click a tree item or the canvas for the same actions. The bar beside a selected
  surface has *Lock*, *Duplicate*, *Curve*, *Delete* and *More* (flip, rotate, fit the
  projector, bring to front, send to back).

## Several at once

Select several surfaces with `Shift` and a click. *Align all* in the inspector then flips, turns, centres or fits
every one of them in one step.

A **group** keeps surfaces together in the Surfaces list, so you can lock or hide them as one:

- *New group from selection* (right-click a selected surface), or *Group selected surfaces* in the
  command palette, makes one.
- *Move to group* puts a surface into another group.
- *Ungroup* (right-click the group) takes the group away and leaves the surfaces where they are.

## The short names

The *More* menu beside a selected surface has one word on each button. Point at it for the rest:

| Button | What it does |
|---|---|
| *Flip* | *Mirror left and right* |
| *Rotate* | *A quarter turn* |
| *Fit* | *Cover the whole projector* |
| *Front* | *Bring in front of every other surface* |
