---
id: always-on
title: lumap stays on: starts with Windows and comes back after a restart
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-09
---
The laptop restarted four times in one day and each time the wall went dark until someone reopened the editor, the show, the ambient and the projector window by hand. Wanted: an opt-in 'Keep the room running' setting that registers lumap to start at sign-in (a per-user Run key or Startup shortcut, platform code in a thin module), reopens the last show, opens its output windows on the remembered displays, turns the ambient on at the current hour and reconnects the camera when it appears; a crash or GPU loss restarts it (the watchdog). A tray-style indicator or a line in the status bar says it is keeping the room. Done: a test of the restore plan from a saved session; the setting writes and removes the start entry.
