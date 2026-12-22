---
id: screens-capture-privacy-and-lock-cover
title: Live screen or window sharing, privacy exclusion, and one-press Cover all
status: untested
priority: 1
area: screens
gear: [laptop-only, projector]
session: laptop-5min
todos: []
added: 2026-12-18
last_tested: ""
---

Takes about 10 minutes. Windows only. Whatever window you share is shown on the wall: close
anything private first.

## Setup

- A show with a surface in **Design**, and the Wall Sim window open (`Ctrl+Shift+M`), or a
  projector plugged in with its window open.
- An ordinary window to share: a browser on a harmless page, or a text editor.

## Steps to try

1. In **Design** select the surface. In the **Library** press **Screen or window** (under
   *Live input*). *See:* a picker with *Windows* and *Whole displays*.
2. Pick the test window and give it a plain name. *See:* its live picture on the surface, on
   the canvas and on the wall.
3. Type in the shared window. *See:* the wall follows within a moment.
4. Press **Cover all** in the top bar. *See:* every shared surface goes pure black at once; the
   button now says **Uncover**.
5. Press **Uncover**. *See:* the window is back.
6. Save the show, close it and open it again. *See:* one line under the top bar, such as *This
   show had 1 window on the wall.*, naming the window, and nothing shared until you press
   **Show it again**.
7. With a projector connected, open the picker again and look at *Whole displays*. *See:* the
   projector's own display cannot be picked.

## What good looks like

- lumap's own window never shows inside a shared display (Windows 10 version 2004 or newer).
- **Cover all** blacks every shared screen in one press, and pictures that leave the computer
  (the companion's view, a phone's preview) show a dark card instead.
- Nothing is shared by itself after opening a show or after an undo: it waits for *Show it*.

## What a fail looks like, and what to note

- A shared window visible after **Cover all**, even for a moment.
- A window shared again by itself when the show opens.
- The wall showing itself inside itself (a mirror tunnel).
- Note: a screenshot, a phone photo of the wall, which program was shared, the status line, and
  the newest log in `%LOCALAPPDATA%\lumap\logs` (it must not hold the window's title).

## Edge cases to poke

- Minimise the shared window, resize it, close it: a plain hint each time, *Choose again* for
  a closed one, and nothing stalls.
- Lock Windows (Windows key and `L`) while sharing, then unlock: the screens are covered, and
  only **Uncover** on this computer brings them back.
- Press **Go live** with a screen uncovered: the check warns, with a **Cover** button.
- Press *Take off* on the surface: what it showed before comes back.

## Back to normal

- Press *Take off* on the shared surface, **Uncover** if covered, and close the show without
  saving.

## Where this stands

- The to-dos this sheet named when it was written (`screens-capture-a-window`,
  `screens-on-a-surface`, `screens-cover-in-one-press`) are not in `todo/` now; the features
  are in the app.
