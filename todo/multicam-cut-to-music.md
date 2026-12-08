---
id: multicam-cut-to-music
title: Cut the angles of a take together on the beat
status: open
priority: 3
area: record
files: [crates/lumap-app/src/editor/record/app.rs]
depends: [multicam-record-angles]
added: 2026-12-08
---
Using the score's bars and loud passages (autoshow), write <show> - take NN - cut.mp4 switching angles on bar lines, holding the wider angle in quiet passages. ffmpeg concat of trimmed pieces, no re-render of the show. See docs/plans/multi-camera.md.
