---
updated: 2026-12-22
related: [room-switch.md, power.md, ../rig/projectors.md]
---
# Keep the room running

Have the room come back by itself when the computer restarts, or put last night's show back with one button
the next evening.

## After a restart: keep the room running

**Before you start:** you need Windows, and a show that is saved and looks right on the wall.

1. Open the show and save it.
2. Open **Menu > Settings...** and go to **Keep the room running**.
3. Tick *Keep the room running (start with Windows)*.

You should see a small **Keeping room** pill in the bar at the bottom. From now on the room comes back when you
sign in to Windows. Untick the box to stop it.

**Note:** Windows has to sign in for lumap to start. If the computer stops at the sign-in screen, the wall
stays dark until somebody signs in.

### What happens, and when

| What | After a restart |
|---|---|
| The show | Goes live at once. The ambient scene is on the wall until the first GO, even if the room's switch is *Off* |
| Each projector | Its window opens on its own display. If the projector is still waking, lumap looks every two seconds and opens the window when it is there |
| The camera | Comes when it answers. The scene, the cues and the controllers do not wait for it |
| A picture that stops | If nothing is drawn for 30 seconds, the **watchdog** starts lumap again |

Windows can give a display another number after a restart. lumap finds it again: see
[A projector keeps its own display](../rig/projectors.md#a-projector-keeps-its-own-display).

### What is kept

What you change live on the ambient scene, and on a projector's soft edges, brightness, contrast and gamma, is
written to the show about two seconds later. An edit you made before going live and did not save stays
unsaved. The master, blackout, surfaces and cues as they stand live are not saved.

## A room that runs all week

What the wall shows stays true for as long as the room runs, with nobody at the computer.

- **What stops is started again.** lumap reads notifications, the song that plays and the computer's load through
  small helper programs. One that stops is started again, after 2 seconds at first and at most every 5
  minutes.
- **What is old says so.** A forecast from yesterday says *as of yesterday 14:20* and is fainter. What is not
  known is *--* or not shown.
- **The scene is safe.** If its saved file is damaged, lumap brings the room back as it was the last time it
  started well, and keeps the damaged file beside it.

The card at the top of **Ambient** has one line for all this: *Room health: all well*. When something is wrong it
says what is missing and what you can do. While live, Perform shows the line only when something is wrong.

## A room that runs all week

What the wall shows stays true for as long as the room runs, with nobody at the computer:

- **What stops is started again.** lumap reads this computer's notifications, its song and its load,
  and holds the displays on, through small helper programs. One that ends or hangs is started again
  after 2 seconds, then 4, 8 and so on, up to every 5 minutes. A computer that slept for the night
  carries on in the morning.
- **What is old says so.** A forecast from yesterday says *as of yesterday 14:20* and is drawn
  fainter. What is not known is *--* or not shown. An error is never put on the wall.
- **The room's scene is safe.** If its saved file is damaged, lumap keeps the damaged file beside it
  (`ambient-room.unreadable.toml`) and brings the room back as it was the last time it started
  well.

The top card in **Ambient** has one line for all this: *Room health: all well*. When something stays
away it says instead how many things need a look, and for each what is missing and what you can do.
While live, Perform and the LIVE LOCK console show the line only when something is wrong.

## The next evening

If you do not leave the room running, one button brings back last night.

1. Turn on the projector and start lumap.
2. On the welcome page, find *Continue last night*.
3. Press **Put last night's show back on the wall**.
4. Press **Go live** when you are ready. lumap never does that for you here.

You should see one sentence that says what came back, above the picture. Press **Noted** to put it away.

- **What comes back:** the show, each projector's window, the master, the cue, the ambient scene (on or off) and the
  workspace you were in. If the wall was blacked out, it still is.
- **A projector that is off:** its window waits, and opens on it the moment you turn it on. It never opens on
  the laptop's screen.
- **Two displays of the same size:** lumap does not guess which is which. Press *Identify* in Rig and pick where
  each projector goes.
- **A quick look:** for each scanned projector lumap lights the wall white and then black, to see whether it
  moved. It leaves that out in a blackout or without a camera, and says so.

*Start fresh instead* hides the card. Your show file stays where it is.

## If it goes wrong

- **The room did not come back:** see
  [After a restart the room did not come back](../reference/troubleshooting.md#after-a-restart-the-room-did-not-come-back).
- **Only part of last night came back:** see
  [Last night's show did not all come back](../reference/troubleshooting.md#last-nights-show-did-not-all-come-back).
- **The picture is on the wrong display:** see [Projectors and displays](../rig/projectors.md).

## How it works

Windows runs this when you sign in, and lists it in Task Manager under Startup apps as lumap:

    lumap show "D:\Rooms\lounge.lumap.toml" --start-up --restart-on-stall 30

The installer offers the same without a file, which starts the show you opened last. A show already chosen in
Settings is kept when lumap is installed again or updated. Other systems are planned.

## Related

- [Power and battery](power.md)
- [The ambient scene](room-switch.md)
