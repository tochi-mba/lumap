---
id: editor-window-fits-a-scaled-laptop
title: The editor's first window fits a 1920x1080 laptop scaled 125%
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: the editor opens 1280x760 points, which at 125% on a 1920x1080 screen with a taskbar puts its bottom edge (the status bar and the lowest buttons) under the taskbar until the window is maximised. Done: the first window is no larger than the work area of the display it opens on (or opens maximised when it would not fit), and remembers the size it was last given.
