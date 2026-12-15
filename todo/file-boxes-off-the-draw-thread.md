---
id: file-boxes-off-the-draw-thread
title: Opening a file box does not hold the wall still
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/panels/dialogs_io.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/mod.rs]
depends: []
added: 2026-12-15
---
Split off live-show-looks-after-itself. Open, Save as, Add songs, Add media and the other boxes in panels/dialogs_io.rs are rfd's blocking ones on the drawing thread, and the projector windows are drawn by the same thread, so the wall stands still while a box is open (read in the code, freeze suspected, not seen on the rig). A live show opens none any more: Ctrl+S in an untitled live show saves by itself, and the live guard is told when a box is open (watchdog ForAPerson). What is left is a wall that shows the editor's picture, or the ambient scene, while somebody picks a file. Do: run each box on a thread of its own, keep what the answer is for, and take it in a later frame; say Choose a file in the box while one is open, and open no second one. FileDialogs stays a trait so the tests can script it. Done: a test with a box that is not answered for ten frames sees frames go on, and the answer is used when it comes.
