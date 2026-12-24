---
id: room-runs-for-a-week
title: A room left on for days: helpers that come back, an old forecast that says so, Room health
status: untested
priority: 2
area: ambient
gear: [projector]
session: overnight-ambient
todos: [room-runs-for-a-week]
added: 2026-12-22
last_tested: ""
---

## Setup

- An ambient scene with a *Weather forecast* (internet allowed, a town typed), a *System HUD* and the notification banner, live on the projector.

## Steps to try

1. Look at the top card in **Ambient**: it says *Room health: all well*.
2. In Task Manager end the PowerShell processes that lumap started. Wait ten seconds, then send yourself a notification.
3. Switch the internet off for two hours, then on again.
4. Leave the room on overnight, with the computer asleep for part of it and the projector off.
5. Make an automation with *Wi-Fi lost*, then switch the Wi-Fi off.

## What good looks like

- No black window ever flashes up over the wall.
- The notification of step 2 reaches the wall; gauges and song are back within seconds.
- The forecast stays, fainter, with *as of* and a time, and is fresh within 15 minutes of the internet coming back.
- In the morning the room is as it was, on the projector, with today's weather.
- The automation of step 5 starts within half a minute.

## Edge cases to poke

- Type a town that does not exist: the wall shows *--*, and the widget's settings and *Room health* say why.
- Unplug the projector for the night and plug it in again in the morning.
