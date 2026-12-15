---
id: projector-close-window-click
title: Close window in the projector inspector closes the window on the first click
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/outputs.rs]
depends: []
added: 2026-12-15
---
Seen once on the rig: three clicks on 'Close window' (inside the button's rectangle as /lab/ui/tree gave it) left the projector window open and unchanged for 75 seconds; the user closed it by hand later. Not established whether the clicks reached lumap: its title bar looked inactive, and the projector window is topmost on another display. Done: find out which (a click on the editor while the projector window has focus must not be swallowed as the click that only activates the window), fix it, and add a UI test that clicks Close window with a window open and sees it closed.
