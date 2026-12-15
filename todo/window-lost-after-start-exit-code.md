---
id: window-lost-after-start-exit-code
title: lumap says why and exits with an error when its window is lost after the start
status: open
priority: 3
area: app
files: [crates/lumap-app/src/editor/event_loop.rs]
depends: []
added: 2026-12-15
---
lumap runs its own event loop round eframe's handler (editor/event_loop.rs). An app that cannot be made is still reported, but when eframe gives up later (the graphics device is lost for good, say) it only writes to the log and ends the loop, so the process exits with code 0: whatever restarts lumap by its exit code takes it for a person closing it. Guess, from reading eframe 's create_native: its handler keeps the error to itself. Do: tell a close a person asked for (close_confirmed, or a clean close request) from any other end of the loop, and return an error for the latter. Done: a unit test over that decision, and the exit code is not 0 when the window went on its own.
