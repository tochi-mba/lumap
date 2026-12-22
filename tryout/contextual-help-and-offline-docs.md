---
id: contextual-help-and-offline-docs
title: Contextual F1 and ? help links opening local offline docs
status: untested
priority: 2
area: ui
gear: [laptop-only]
session: laptop-5min
todos: [help-f1-opens-the-page-you-are-on]
added: 2026-12-18
last_tested: ""
---

Takes about 5 minutes. Laptop only.

## Setup

- lumap installed from the installer (the help pages sit beside the app), open on any show.
- No projector window open for steps 1 to 3. Wi-Fi on at first.

## Steps to try

1. Open **Design** and press `F1`. *See:* the list of every key lumap knows, inside lumap.
   Press `F1` again (or `Escape`). *See:* it closes.
2. Press the `?` button in the header of **Design**, then of **Rig**, **Ambient**,
   **Interactive** and **Perform**. *See:* each time the guide's page for that workspace, in
   your browser, opened from this computer.
3. Press the small `?` beside a card's title or a technical word on three different cards (the
   *Camera* card in Rig, **Settings -> Speakers**, *AI Companion* in Interactive). Right-click
   a slider and choose *Help:* and its name. *See:* the page, at the right heading.
4. Switch the Wi-Fi off and press three more `?` buttons. *See:* the pages still open.
5. Open a projector window (the output pill, *Show on wall*; with no projector, a second
   screen will do) and press a `?` button. *See:* no browser; a dark *Help* sheet inside lumap
   with the address, **Copy link** and a code for your phone.

## What good looks like

- Every `?` lands on a real page and heading: never a missing page, never just the front page.
- Help never opens a browser over a wall that is showing, and never in show mode.
- Offline, the pages are the same.

## What a fail looks like, and what to note

- A browser that says the file was not found. A `?` that does nothing.
- A browser window on the projector's display.
- Note: which `?` it was (the card and the word beside it), the address the browser shows, and
  the newest log in `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- `F1` while a dialog or the command palette (`Ctrl+K`) is open.
- `?` on the keyboard while a text box has the keyboard: it types a question mark.
- A lumap run from a build folder, with no pages beside it: it should fall back to the online
  guide, and say so offline.

## Back to normal

- Wi-Fi on again. Close the browser tabs and the projector window.

## Where this stands

- The to-do this sheet named when it was written, `app-help-opens-docs`, is not in `todo/` now;
  the feature is in the app.
- The guide's search and glossary links are part of the website's pages, not of lumap: try
  them in the browser as you would any page.
- Not built yet: `F1` opening the guide's page for the workspace you are in. `F1` and `?` on
  the keyboard open the list of keys; the guide (The window, Built-in help) says they jump to
  the matching page. To-do: `help-f1-opens-the-page-you-are-on`.
