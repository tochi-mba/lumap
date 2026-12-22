---
id: projector-keeps-its-own-display
title: The show opens on the projector, never on the laptop, whatever Windows calls it
status: untested
priority: 1
area: rig
gear: [projector]
session: dark-room-projector
todos: [projector-opens-on-the-right-display]
added: 2026-12-22
last_tested: ""
---

## Setup

- A saved show with the projector on, placed on its display, and saved once more with this version.
- A second screen, or an app that makes an extra screen, if there is one.

## Steps to try

1. Close lumap, restart the computer, open the show and turn the projector's picture on.
2. Turn the projector off with the show open. Turn it on again.
3. Plug the projector into another port, or through another adapter.
4. With the projector off, plug in another screen.
5. Set the projector to another resolution of the same shape, then to a 4:3 one.
6. Do steps 2 and 4 again during a live show.

## What good looks like

- The picture is on the projector every time. Nothing ever opens on the laptop's own screen.
- On another port the line above the canvas says so once, and **It is right** ends it for good.
- With the projector off and another screen there, the line offers that screen and nothing opens on it before the press.
- In the same shape the picture still fits its surfaces. In 4:3 there are black bars and the surfaces keep their shape.

## Edge cases to poke

- Look for a moment of the picture on the laptop in the first seconds after the displays change, while lumap is still reading which is which.
- Start lumap with the computer, before the projector is awake.
- Connect with a remote desktop while the show is up.
- Two projectors of the same model, with their cables changed over.
