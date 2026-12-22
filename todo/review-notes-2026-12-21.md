---
id: review-notes-2026-12-21
title: Two small things left from the second independent review
status: open
priority: 3
area: app
files: [crates/lumap-session/src/state/room_loops.rs, crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/mod.rs]
depends: []
added: 2026-12-21
---
Independent review of 2026-12-21. Notes 1 (a ready update is said while a projector window is
open) and 2 (a large `companion_view` gets through the MCP bridge) were written on 2026-12-22, not
built or run: docs/plans/untested/review-notes-2026-12-21.md. Numbers 3 and 4 are left, each a
change of its own.

3. **A sound replaced at the same path keeps playing the old one.** True, under another name than
   the review gave: `wall_loop_clips` in `crates/lumap-session/src/state/room_loops.rs` keeps each
   decoded sound in `LoopDecodes::ready` by its clip id (`custom:<path>`) until no loop uses it, so
   a new `clap.wav` with the old name is not heard while its loop stands. One that could not be
   decoded (`failed`) is not tried again either when its file is put right. The sound crew holds
   this file. The cure: remember the file's modified time with the clip and decode again when it
   changed, looking at the time on the decode's thread, not on every frame (a network drive that
   does not answer must not hold the picture). Done: a test replaces a file at the same path and
   hears the new clip.
4. **Repairs and the show file.** Two parts.
   - `write_kept` (`crates/lumap-session/src/state/keep.rs`) reads the show with `Project::load`,
     which repairs it, and saves it, so repairs reach the disk during a live show though nobody
     saved. Its own comment ("Only those values change in the file") is not strictly true; the one
     in `state/mod.rs` ("Opening a show never changes its file") is, because opening writes
     nothing. To decide: may it? If yes, correct the comment in `keep.rs`; if no, it needs a load
     that does not repair. This is saving: not written-first.
   - `open_in_as` (`state/mod.rs`) and putting back an earlier version (`state/versions.rs`) join
     every repair into one status line. "The first, and 3 more" needs a place for the rest first:
     the log may not have them (a repair of a song names the song, and the logs hold no song
     titles) and the status line is plain text with nothing on hover. `open_repair_tests.rs` checks that the
     status names two repairs at once, so that test changes with it.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice.
