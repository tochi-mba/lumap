---
id: screens-capture-privacy-and-lock-cover
title: Live screen or window sharing, privacy exclusion, and one-press Cover all
status: untested
priority: 1
area: screens
gear: [laptop-only, projector]
session: laptop-5min
todos: [screens-capture-a-window, screens-on-a-surface, screens-cover-in-one-press]
added: 2026-12-18
last_tested: ""
---

## Setup

- Open a project with a surface in **Design** and enable **Simulated wall** (optionally connect a secondary display or projector).
- Open a normal desktop window (such as a browser or terminal) to share.

## Steps to try

1. In **Design**'s Library, click **Screen or window** to open the live picker sheet (*Windows* and *Whole displays*).
2. Pick the test window and map it onto a surface; confirm live frames appear on the surface while lumap's own editor window is excluded when sharing a whole display on Windows 10 2004+.
3. Press **Cover all** (privacy blackout) in the top bar / output controls; check that all shared surfaces drop to `#000000` blackout immediately and any exported preview/companion picture redacts covered screen feeds.
4. Click **Uncover** to resume sharing, then save and reopen the project to confirm live screen shares do not auto-start unprompted on load or undo.
5. With a projector connected, inspect the *Whole displays* list and verify the projector output display warns against mirror feedback.

## What good looks like

- Window thumbnails update cleanly in the picker without capturing lumap's own UI over itself.
- **Cover all** blanks shared screen outputs and redacts pictures leaving the computer in one press, with clear **Uncover** wording.
- Closing or minimizing the shared window displays a clear status hint instead of freezing the UI.

## Edge cases to poke

- Minimize the shared window, resize it, and close it while live to verify graceful hints and no frame-loop stalls.
- Lock the Windows session (`Win+L`) or sleep/wake while a screen share is active and verify automatic lock/sleep cover engages before unlocking.
- Check Go-Live preflight warning when **Cover all** is still active or a projector display is selected for whole-display capture.
