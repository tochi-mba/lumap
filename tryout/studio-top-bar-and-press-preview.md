---
id: studio-top-bar-and-press-preview
title: Studio top bar toggles, press previews, and Library tile feedback
status: untested
priority: 1
area: ui
gear: [laptop-only]
session: laptop-5min
todos: [focus-you-can-see-and-menus-without-a-mouse]
added: 2026-12-18
last_tested: ""
---

Takes about 5 minutes. Laptop only: nothing goes on a wall, so there is nothing to look away
from.

## Setup

- lumap open on the laptop with no projector plugged in.
- A show with at least two surfaces (on the welcome screen, **Try it**, *Start from the demo*
  gives one).
- Press **Wall Sim** above the canvas (`Ctrl+Shift+M`). *See:* the small window *Simulated
  Wall* over the editor.

## Steps to try

1. Press the output pill at the top right (it says `Output: Off`). *See:* *Output & Wall
   Routing* with its list. Press *Hold the wall*. *See:* the pill says `HOLDING WALL` and the
   line above the canvas says *Wall held*. Press *Let it follow again*.
2. Press **Blackout** in the top bar. *See:* the button now says *End blackout*, the pill says
   `BLACKOUT`, and the line above the canvas says *The wall is black. Blackout is on.* Press
   *End blackout*.
3. Drag the lumap window narrow (less than about a hand's width of toolbar is left). *See:*
   **Studio** and **Starter** become one button, *Show more tools* or *Show fewer tools*, and
   **Blackout** is still there. Press the one button twice.
4. Open **Design**, tab **Library**. Rest the pointer on a tile, then move through the tiles
   with `Tab`. *See:* a preview of the tile on the canvas and in the Wall Sim window, and
   nothing changed in the show.
5. Select a surface and press a tile once. *See:* it is on the surface, and the tile has a
   bright edge. Press the same tile again. *See:* what was there before is back.
6. Lock the only surface (the lock on its row in **Surfaces**, or `L`), then press a tile.
   *See:* a red message that stays, says what to do, and has **Dismiss**.

## What good looks like

- Every switch shows plainly whether it is on, keeps its place and its name, and the wording
  while it is on says how to end it (*End blackout*, *Let it follow again*).
- Resting on a tile or reaching it with `Tab` previews it without changing the show; a press
  applies it; a second press brings back what was there.
- What could not be done stays on screen, in red, until **Dismiss**.

## What a fail looks like, and what to note

- A switch whose state you cannot tell. **Blackout** out of reach in a narrow window.
- A preview that stays after the pointer has left, or that changed the show.
- An error that vanishes after a few seconds.
- Note: a screenshot (Windows key, `Shift` and `S`), how wide the window was, and the newest
  log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- `Tab` quickly through the top bar and the tiles, pressing `Space` and `Enter`: no focus ring
  or preview sticks.
- `Ctrl+Z` after pressing a tile, and after **Blackout**: the tile is undone; the blackout is
  not an edit and stays as it is.
- Make the window full size again after the narrow one: every button comes back.
- Press `B` while a text box has the keyboard: it types a b, and does not black out.

## Back to normal

- End the blackout, let the wall follow again, unlock the surface, close the Wall Sim window
  (*Close*). Close the demo without saving.

## Where this stands

- The to-dos this sheet named when it was written (`controls-top-bar`,
  `controls-press-preview`, `controls-library-and-effects`) are not in `todo/` now; the features
  are in the app. Open to-do near it: `focus-you-can-see-and-menus-without-a-mouse`.
