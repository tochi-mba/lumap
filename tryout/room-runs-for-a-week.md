---
id: room-runs-for-a-week
title: A room left on for days: helpers that come back, an old forecast that says so, Room health
status: untested
priority: 2
area: ambient
gear: [projector]
session: overnight-ambient
todos: [automations-the-dead-wifi-card-goes]
added: 2026-12-22
last_tested: ""
---

Takes 15 minutes to set up, one night, and 10 minutes in the morning. Step 3 needs the
internet off for two hours: do it when nobody needs it. Step 2 ends programs in Task Manager:
end only the PowerShell ones lumap started (they are listed under lumap), nothing else.

## Setup

- An ambient scene with a *Weather forecast* (internet allowed, a town typed), a *System HUD*
  and the notification banner, live on the projector.
- Write down the time you start.

## Steps to try

1. Open **Ambient** and look at the top card. *See:* *Room health: all well*.
2. Open Task Manager, find lumap, open its group and end the PowerShell processes under it.
   Wait ten seconds, then send yourself a notification. *See:* the notification on the wall;
   the gauges and the song's name are back within seconds; no black window flashes up.
3. Switch the internet off for two hours, then on again. *See, while off:* the forecast stays,
   fainter, with *as of* and a time. *See, after:* a fresh forecast within 15 minutes.
4. Leave the room on overnight. Let the computer sleep for part of the night and switch the
   projector off. In the morning wake both. *See:* the room as it was, on the projector, with
   today's weather.
5. On the right rail open **Automations**, *More ideas*, press **+ Blank rule** and build it:
   when *Wi-Fi lost*, a notice on the wall. Switch the Wi-Fi off. *See:* the notice within half a minute.

## What good looks like

- No black window ever flashes up over the wall.
- A helper that was ended comes back by itself, and *Room health* said so meanwhile.
- An old forecast always says how old it is.
- In the morning the room is on the projector, not on the laptop's own screen.

## What a fail looks like, and what to note

- A black window over the wall. Gauges that stay empty. A forecast from yesterday with no
  *as of*. The room on the wrong screen in the morning.
- Note: the times, the *Room health* card's words (a photo), a photo of the wall, and the
  logs in `%LOCALAPPDATA%\lumap\logs` from that night. **Menu > Help > Save a report** after
  the next start gives the report of the night's run.

## Edge cases to poke

- Type a town that does not exist: the wall shows *--*, and the widget's settings and *Room health* say why.
- Unplug the projector for the night and plug it in again in the morning.
- Leave it for three days, not one, and look at the memory lumap uses in Task Manager each
  morning: note the number.

## Back to normal

- Internet and Wi-Fi on, the projector on, remove the test rule, and type your real town back.

## Where this stands

- The ready-made idea *When Wi-Fi drops* always says *Needs Wi-Fi status* and cannot be used; it
  is being removed (to-do `automations-the-dead-wifi-card-goes`). The rule of step 5 is made by
  hand and should work: if it shows nothing, that is new.
- The to-do this sheet named when it was written, `room-runs-for-a-week`, is not in `todo/`
  now; the feature is in the app.
