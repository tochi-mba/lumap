---
updated: 2026-12-29
related: [surfaces.md, canvas.md]
---
# Align, lock and order

Line surfaces up, lock the finished ones and choose which is on top.

## One surface

Select it first. Most of these are in more than one place:

| To do this | Do this |
|---|---|
| Lock it, so that nothing changes its shape or place | `L`, or *Lock* on the bar beside it. The handles go away, disabled edit controls say *Locked. Press L to unlock.*, and drags, nudges, Align, Precise fields, *Fill the whole picture*, Delete and mask edits are refused until unlocked. The same again unlocks it. |
| Make a copy | `Ctrl+D`, or *Duplicate* on the bar beside it |
| Put it in front or behind | *Front*, *Up*, *Down* and *Back* under *Layer order*, or drag its row in the *Layers* list |
| Turn or mirror it | The *Align* menu: *Flip horizontal*, *Flip vertical* |
| Put it in the middle | The *Align* menu: *Centre* |
| Give it the shape of its content | The *Align* menu: *Match the content's shape* |
| Give it another name | The name at the top of the inspector |
| Delete it | `Delete`, or the button at the end of the inspector |

The *Align* menu is under *Arrange* in the inspector's *Transform* tab. It turns a surface by a
quarter too.

A right-click on a surface's row in the *Layers* list, or the *...* on the row, opens a menu with the
rest: see [The canvas](canvas.md#right-click-menus).

## What Lock protects

Lock is about a surface's **shape and place**:

- Dragging, arrow-key nudges, *Fill the whole picture*, *Align*, *Precise* fields, cut-out/mask edits, *Delete*, and camera square/snap/level edits are refused with one status line (*"Left wall is locked. Press L to unlock it."*).
- Clicks on the canvas pass straight through a locked surface to whatever lies underneath. Select the locked surface from the *Layers* list (where it shows a padlock and *Locked*) to unlock it.
- Cues and live values (*Opacity*, *Level*, *Visible*) still play on a locked surface.
- Locking and unlocking are each one Undo step.

## The bar beside a surface

A selected surface has a small bar with *Lock*, *Duplicate* and *More*. Most buttons in *More* have
one word. Point at one for the rest:

| Button | What it does |
|---|---|
| *Flip* | *Mirror left and right* |
| *Rotate* | *A quarter turn* |
| *Fill the whole picture* | Makes the surface as large as the projector's picture |
| *Front* | *Bring in front of every other surface* |
| *Back* | *Send behind every other surface* |

## Several at once

Select several surfaces with `Shift` and a click, or drag a box round them on empty canvas. The
inspector then works on all of them:

- *Show all*, *Hide all*, *Lock all*, *Unlock all*, *Duplicate all* and *Delete selected* do what they
  say.
- *Align all* flips, turns, centres or fits every one of them in one step.
- *Fit all to scan* lines them all up with what the scan saw, in the ways of
  [*Fit to scan*](whole-room.md#map-with-the-wall). It says how many moved, how many fitted already,
  and which could not be fitted and why.

One Undo takes all of it back.

## Groups

A **group** keeps surfaces together in the *Layers* list, so you can lock or hide them as one.

1. Select the surfaces.
2. Right-click one of them and choose *New group from selection*.

| To do this | Right-click | Choose |
|---|---|---|
| Put a surface into a group | The surface | *Add to group*, or *Move to group* when it is in one already |
| Take a surface out | The surface | *Remove from group* |
| Give the group a name | The group | *New group name*, then *Rename group* |
| Move the group in front or behind | The group | *Move group forward*, *Move group backward*, *Bring group to front*, *Send group to back* |
| Hide or lock all of it | The group | *Hide group*, *Lock group* |
| Take the group away | The group | *Ungroup*. The surfaces stay where they are. |
