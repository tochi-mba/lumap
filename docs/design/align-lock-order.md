---
updated: 2026-12-22
related: [surfaces.md, canvas.md]
---
# Align, lock and order

Line surfaces up, lock the finished ones and choose which is on top.

- **Align** menu: flip horizontal/vertical, rotate 90°, centre, match the
  source's aspect.
- **Lock** (`L`) keeps a finished surface as it is (see [Locked surfaces](#locked-surfaces)).
  **Duplicate** (Ctrl+D), **Up**, **Down**, **Front** and **Back** under *Layer order* change draw order, rename in the inspector,
  the *...* on a row of the tree, or a right-click there or on the canvas, for the same actions. The bar beside a selected
  surface has *Lock*, *Duplicate* and *More* (flip, rotate, fill the whole picture, bring to
  front, send to back). *Bend it* and *Delete* are in the surface's inspector.

## Locked surfaces

A lock holds a surface's shape, its place on the projector and its cut-outs. A padlock and the word
*locked* mark it in the Surfaces list, and its card in the inspector says so too.

- It has no handles, and what would change its shape is greyed out: *Fill the whole picture*, *Align*,
  *Bend it*, *Fit to scan*, the *Precise* numbers, *+ cut-out* and *Delete*. An arrow key or `Delete`
  says "wall-left is locked. Press L to unlock it."
- On the canvas, clicks, drags and the selection box go through it to what is under it. To choose it,
  press its name in the Surfaces list. A right-click on the canvas still finds it, to unlock it.
- With several surfaces chosen, *Align all*, *Delete selected* and the arrow keys change the others
  and say which stayed. The arrow keys do nothing while the locked one is the one chosen last.
- What it shows can still change: its content, crop, opacity, level and layer order. Cues play on it as
  before.
- Deleting its projector takes it along. A new scan, or an alignment check you apply, moves it with
  the wall. A corner sent by OSC, MIDI or the phone still moves it.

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
