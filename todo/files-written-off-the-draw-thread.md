---
id: files-written-off-the-draw-thread
title: Saving never holds the wall: shows, autosaves and the room file are written on a thread
status: open
priority: 1
area: app
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/ambient_room.rs]
depends: []
added: 2026-12-15
---
Split from nothing-lost-while-live. The autosave (every 10 s while something is not saved), the projector settings kept in a live show (state/keep.rs write_kept) and the ambient room file are written and flushed (sync_all) on the thread that draws the projector windows; a slow disk or a virus scanner is a missed picture. Do: take a copy of the show on the draw thread and write it on one writer thread that keeps the order, so a delete (drop_autosave after a save) never overtakes the write before it, and closing waits for it. Errors come back to the status line. Done: a test with a writer that takes a second shows frames going on, and save then delete leaves no autosave.

Added 2026-12-22 (to-do review).

Where it lives: `crates/lumap-session/src/autosave.rs` (the write with `sync_all`), `autosave_due_in` and
`drop_autosave` in `crates/lumap-session/src/state/session.rs`, `write_kept` in `crates/lumap-session/src/state/keep.rs`, the room
file in `crates/lumap-session/src/state/ambient_room.rs` (and `autosave_now` in `state/ambient.rs`). A thread
that should show in a hang report registers with `lumap_core::flight::thread`.

Also on that thread (found 2026-12-22): `save_takeover` (`state/ambient_atmosphere.rs`) writes and flushes
the override file for every message of an ambient fader while an automation is held off, so a fader being
moved writes about once a frame, and logs a warning each time when the settings folder is full. Write it
once the fader has settled.

UI/UX: mostly none: the wall no longer stutters when the disk is slow. What a person can
notice and must be right:
- A failed write still reaches the status line, a moment later than today, with a next step:
  "Could not save a safety copy: <reason>. Check the disk has room, then press Ctrl+S."
- Ctrl+S by hand: "Saved" is said only when the bytes are on disk, not when the copy was
  taken. Closing lumap waits for the writer (with the words "Saving..." if it takes more than
  half a second) and never loses the last save.
- During a show nothing changes on the projector, and blackout is not delayed by a write.

Done looks like, added: the slow-writer test drives the real autosave path of the session
(not the writer alone) and counts frames; closing with a write in flight leaves a whole file
(read it back); an error from the writer shows in the status line in a UI test
(`crates/lumap-app/src/editor/ui_tests/autosave_tests.rs`). Files written by a person's Save are reviewed by someone
who did not write the change.

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U12: settings-written-off-the-frame waits for the writer thread this to-do builds.

Note (2026-12-22, worktree-agent-af24922895334f7d4): Found while reviewing autosave-failing-does-not-retry-every-frame: during a show these still write (and sync) on the draw thread. In the show's folder: autosave_now (state/ambient.rs; called on each change of the ambient scene, a rule, the companion, a palette, an undo), write_kept through put_live_into (state/keep.rs; the show's file and each autosave, after reading them), Save and Save As (state/versions.rs write_show), keep_unsaved between a playlist's shows. In the settings folder: write_safety_copy (state/safety_copy.rs), settle_private, keep_consents, keep_room_ambient, save_takeover. A network folder that went away holds the picture for as long as the system takes to answer: once per show now, as a folder that failed is left alone until the show ends (waits_for_the_show_to_end). Keep that rule when the writes move.

Note (2026-12-22, second-reader-a023): Found 2026-12-22 by the second reader of playlist-keeps-live-changes-when-the-folder-fails, by reading, not run. THE WALL FREEZES AT THE END OF A LIVE SESSION, in front of people: exit_show_mode (state/session.rs) runs write_kept(INFINITY) and write_left (state/left_shows.rs) on the thread that draws the projector windows, before show_mode is off. Each network folder that does not answer costs a time-out (20 s or more on Windows), and the open show's own folder several (write_own_kept in state/keep.rs reads the file and its autosave more than once before it writes). The wall holds its last picture, and Blackout and Escape do nothing. After 20 s the watchdog (LIVE_LIMIT in watchdog.rs) takes it for a stuck live show and starts lumap again, LIVE, though the person has just ended the show; the desktop shows meanwhile. The same when lumap is closed from the show, and for one time-out when a playlist's show leaves the wall. What is in a safety copy survives; what is only in memory does not. Done, added: the end of a session with a folder that takes 30 s to answer keeps drawing, takes Blackout, and does not start again live.
