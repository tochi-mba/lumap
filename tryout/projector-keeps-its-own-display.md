---
id: projector-keeps-its-own-display
title: The show opens on the projector, never on the laptop, whatever Windows calls it
status: untested
priority: 1
area: rig
gear: [projector]
session: dark-room-projector
todos: []
added: 2026-12-22
last_tested: ""
---

Takes about 30 minutes, with one restart of the computer. Do not look into the projector's
lens while you plug cables.

## Setup

- A saved show with the projector on, placed on its display in **Rig**, and saved once more
  with this version of lumap.
- A second screen, or an app that makes an extra screen, if there is one. Another socket or
  adapter for the projector.
- Watch the laptop's own screen through every step: that is where a fail shows.

## Steps to try

1. Close lumap, restart the computer, open the show, and press the output pill at the top
   right, then *Show on wall*. *See:* the picture on the projector; the pill says `LIVE: Disp`
   and a number.
2. Turn the projector off with the show open. *See:* the pill says `DISCONNECTED`. Turn it on
   again. *See:* the picture comes back on the projector.
3. Plug the projector into another socket, or through another adapter. *See:* a line above the
   canvas that says so, once, with **It is right**. Press it.
4. With the projector off, plug in the other screen. *See:* the line offers that screen, and
   nothing opens on it before you press.
5. In Windows' display settings set the projector to another resolution of the same shape,
   then to a 4:3 one.
6. Do steps 2 and 4 again during a live show (**Go live**, then twice `Escape` to leave).
7. During a live show, move the projector to another socket. *See:* the wall stays dark, and the
   live bar offers **Put ... on ...**. Press it: the picture starts there.

## What good looks like

- The picture is on the projector every time. Nothing ever opens on the laptop's own screen.
- **It is right** ends the question for good: the line does not come back on the next start.
- In the same shape the picture still fits its surfaces. In 4:3 there are black bars and the
  surfaces keep their shape.

## What a fail looks like, and what to note

- The show's picture on the laptop's screen, even for one second after the displays change.
- The same question again after **It is right**.
- Surfaces squeezed after a change of resolution.
- Note: which step, what Windows calls each display (Settings > System > Display), a phone
  photo of both screens, the line above the canvas word for word, and the newest log in
  `%LOCALAPPDATA%\lumap\logs`.

## Edge cases to poke

- Start lumap with the computer, before the projector is awake.
- Connect with a remote desktop while the show is up.
- Two projectors of the same model, with their cables changed over: lumap should ask (*Flash
  the names* in the output pill shows which is which).
- `Ctrl+Shift+D` closes every projector window: nothing reopens by itself.

## Back to normal

- Projector back in its usual socket and at its usual resolution, the extra screen unplugged,
  the show saved.

## Where this stands

- The to-do this sheet named when it was written, `projector-opens-on-the-right-display`, is
  not in `todo/` now; the feature is in the app.
