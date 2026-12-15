---
id: files-written-off-the-draw-thread
title: Saving never holds the wall: shows, autosaves and the room file are written on a thread
status: open
priority: 3
area: app
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/ambient_room.rs]
depends: []
added: 2026-12-15
---
Split from nothing-lost-while-live. The autosave (every 10 s while something is not saved), the projector settings kept in a live show (state/keep.rs write_kept) and the ambient room file are written and flushed (sync_all) on the thread that draws the projector windows; a slow disk or a virus scanner is a missed picture. Do: take a copy of the show on the draw thread and write it on one writer thread that keeps the order, so a delete (drop_autosave after a save) never overtakes the write before it, and closing waits for it. Errors come back to the status line. Done: a test with a writer that takes a second shows frames going on, and save then delete leaves no autosave.
