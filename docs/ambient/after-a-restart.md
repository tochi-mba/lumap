---
updated: 2026-12-22
related: [room-switch.md, power.md, ../rig/projectors.md]
---
# Keep the room running

Have the room come back by itself when the computer restarts, or put last night's show back
with one button the next evening.

## After a restart: keep the room running

A room that is always on has to come back by itself when the computer restarts (an update, a
power cut), with nobody at the keyboard. Open the show, save it, then tick **Settings ▸ Keep the room running ▸ Keep the room running (start with Windows)**. While active for the open show, the bottom status bar shows a subtle **Keeping room** pill. From then on, when you sign in to
Windows, lumap runs

    lumap show "D:\Rooms\lounge.lumap.toml" --start-up --restart-on-stall 30

and the room comes back on its own:

- **Live, with the ambient scene up.** Show mode at once and the ambient scene on the wall,
  even if the room switch is *Off*, until the first GO. A show with no ambient scene goes
  live as it is.
- **Each projector on its display.** Every enabled output opens on the display it was placed
  on. A projector often wakes after Windows has signed in: until its display is there the
  window waits, closed, and lumap looks for the display every two seconds and opens the window
  on it, full screen, the moment it arrives. A display that Windows numbered afresh
  (`DISPLAY3` where it was `DISPLAY2`) is found again: see
  [A projector keeps its own display](../rig/projectors.md#a-projector-keeps-its-own-display).
- **The camera when it answers.** The show's own camera is used. A phone camera is often
  locked or asleep for a while after a restart: nothing waits for it. Camera content is black
  until its first picture and is tried again by itself; the ambient scene, the cues and the
  controllers run meanwhile.
- **A watchdog.** If the picture ever stops drawing for 30 seconds lumap starts itself again.

Untick the box to stop it. Windows lists it in Task Manager ▸ Startup apps as *lumap*. The
installer offers the same, *Start with Windows: go live with the show opened last*, which runs
`lumap show --start-up` with no file: the show opened most recently. A show already chosen in
Settings is kept when lumap is installed again or updated. Other systems are planned.

**Changes made live are kept.** A projector's own settings changed while live (from the phone
remote, OSC, MIDI or the lab), such as a soft edge's width
(`/output/<id>/blend/<edge>/width`), the blend gamma, brightness, contrast or gamma, are written
to the show file by themselves two seconds after the last change, when show mode is left, and
when lumap closes, so a restart does not lose them. Only those values are written: an edit
made before going live and not saved stays unsaved, and the master, blackout, surfaces and
cues as they stand live are not saved.

## The next evening

lumap remembers the show you had open. When it closes, and every minute while it runs, it notes
the show, its projector windows, the master, the cue, whether the ambient scene was on and the
workspace you were in. The next time it opens, the welcome page has a card, *Continue last
night*, with one bright button: **Put last night's show back on the wall**.

- **The show and its projectors.** The show opens, and so does the window of each projector
  whose display is there. A display that Windows named afresh is found by its size. When two
  displays have that size, lumap does not guess: the line asks you to press *Identify* in Rig
  and pick where each projector goes.
- **A projector that is off waits.** Its window waits for its own display and opens there, full
  screen, the moment you turn the projector on. It never opens on the laptop's screen. The line
  says *Turn on the projector. It starts by itself when it appears.*
- **The rest as it was.** The master, the cue, the ambient scene (on or off) and the workspace
  come back.
- **Never live by itself.** Show mode stays off until you press **Go live**. A blackout stays
  on: under it the cue is chosen but not run.
- **A quiet check that the projector did not move.** For each scanned projector it opened, lumap
  shows the same white and black as **Check position** and compares what the camera sees with
  the scan, and does the same for a projector that comes on later. It does not light the wall
  under a blackout or without a camera, and says so.

What it did stays in one sentence beside the line about the wall, above the canvas and in the
live console: what came back, which projector to turn on, what the check found. It stays until
you press **Noted** or open another show. *Start fresh instead* hides the card; the show file
stays where it is.
