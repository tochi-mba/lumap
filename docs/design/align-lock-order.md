---
updated: 2026-12-15
related: [surfaces.md, canvas.md]
---
# Align, lock and order

Line surfaces up, lock the finished ones and choose which is on top.

- **Align** menu: flip horizontal/vertical, rotate 90°, centre, match the
  source's aspect.
- **Lock** (`L`) keeps a finished surface as it is: see [below](#what-a-lock-holds).
  **Duplicate** (Ctrl+D), **Up**, **Down**, **Front** and **Back** under *Layer order* change draw order, rename in the inspector or
  with a double-click on the name in the list (`F2`; Enter keeps the name, Escape the old one),
  the *...* on a row of the tree, or a right-click there or on the canvas, for the same actions. The bar beside a selected
  surface has *Lock*, *Duplicate* and *More* (flip, rotate, fill the whole picture, bring to
  front, send to back). *Bend it* and *Delete* are in the surface's inspector.

## What a lock holds

A lock is about shape and place. A locked surface cannot be moved, bent, resized, cut out, deleted
or put on another layer by hand in the editor: on the canvas, with a key, a number or a menu. The
line at the bottom says "wall-left is locked. Press L to unlock it." Its row and its card show a padlock and the word *Locked*, and the buttons that would change it are
greyed out.

On the canvas a locked surface does not catch clicks: they go to what is under it. Select it in the
list to unlock it. A right-click with nothing else under it still opens its menu.

What it shows is free: content, crop, opacity, level and *Visible* can change. A lock never holds up
a show: cues, rules, OSC, MIDI and the phone still move and fade it, and Undo works.
Deleting a projector deletes its locked surfaces too, after asking.

## Several at once

Select several surfaces with `Shift` and a click. *Align all* in the inspector then flips, turns, centres or fits
every one of them in one step. *Fit all to scan* beside it lines them all up with what the scan saw
(the ways are those of [*Fit to scan*](whole-room.md#map-with-the-wall)). It says how many moved, how
many fitted already, and which could not be fitted and why. One Undo takes all of it back.
Locked surfaces among them stay where they are, and the line at the bottom says how many.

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
