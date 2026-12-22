---
id: settings-written-off-the-frame
title: Settings and last night are not written with fsync on the frame thread
status: open
priority: 3
area: app
files: [crates/lumap-session/src/settings.rs]
depends: [files-written-off-the-draw-thread]
added: 2026-12-20
---
Settings (and last-night.toml) are written with fsync on the frame thread on every Co-Pilot cost event (editor/copilot.rs 107-121, editor/mod.rs 590, settings.rs 692-728). Move them to the writer thread planned in files-written-off-the-draw-thread.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

`crates/lumap-session/src/settings.rs` (the write with fsync, about lines 692 to 728; `load_saying` at 733), `crates/lumap-app/src/editor/copilot.rs` (about 107 to 121), `crates/lumap-app/src/editor/mod.rs` (about 590), last night's file `crates/lumap-app/src/editor/last_night.rs`. Line numbers may have moved. The writer thread is the work of files-written-off-the-draw-thread (on the list): this task waits for it in fact, though `depends:` is empty; do that one first or do both together.

## Done looks like

- No fsync on the frame thread for settings or `last-night.toml`: the frame thread hands the bytes to the writer and returns.
- Order is kept (the last write wins), a write in flight is finished before lumap closes, and a crash leaves either the old or the new file, never half (write to a temp name, then rename, as now).
- A test with a slow fake disk (a writer that sleeps 200 ms) drives a Co-Pilot cost event through the editor and finds the frame returned at once and the file right afterwards; a second test closes during a write and finds the new file whole.
- Co-Pilot cost events are batched: many in a second make one write.

## UI/UX

No UI: no control or words change. What a person may notice: no small hitch in the wall's picture while the AI assistant is working on a slow disk. If a write fails the person is told as today (keep that message; test it still appears). CHANGELOG under Fixed only if a hitch was measured; say the measured time.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U12: the writer thread is built in files-written-off-the-draw-thread; added to depends.
