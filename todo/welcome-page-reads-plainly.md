---
id: welcome-page-reads-plainly
title: The welcome page names displays plainly and its buttons line up
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: the welcome page lists displays by their raw Windows names (\\.\DISPLAY1), says 'Create 1 projector(s)', draws 'New Empty Room' shorter than the buttons beside it, and its step chips light '3. Effect' while '2. Scan' is not lit. Done: displays read 'Display 2 (1920x1080)', counts are worded for one and for several, the buttons share a width, the chips light in order, and the doc screenshots are rerun.
