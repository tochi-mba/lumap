---
id: a-long-film-is-not-a-dead-disk
title: A film that takes long to finish keeps its music and is not called a dead disk
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/mod.rs, crates/lumap-sources/src/recorder/writer.rs, crates/lumap-sources/src/recorder/finish_tests.rs]
depends: []
added: 2026-12-22
---
Split from recorder-leftovers-are-its-own (fault 2 of the review of 2026-12-20).

A long film is reported as its disk having stopped answering, and gets no music. Read again 2026-12-22: Recorder::poll_with sets job.killed 15 s (HANG) after the stop whether or not there was an encoder to end. Writer::close has already taken the killer away by then, while files::finish copies the film (allowed 30 s and a second for every 2 MB), so a film that is only slow to copy is called hung. Set killed only when something was killed.

It should finish, with its music, and say "Finishing the recording" until it has. A disk that really stopped answering is still said, and is not written to again.

UI/UX: no new controls; no false "disk stopped answering". Nothing changes on the wall.

Done looks like: a test through Recorder with FakeEncoders (it needs a tidy that can be held up) where finishing takes longer than HANG: the film has its music and no problem is said; the hung-disk test in finish_tests.rs still passes.

## Docs & ADRs to update

- CHANGELOG.md, one line under fixes; docs/perform/recording.md, 'Disks', if a sentence there is now wrong.

Note (2026-12-22, worktree-agent-afa7dae387120f002): Written 2026-12-22, not built or run: see docs/plans/untested/a-long-film-is-not-a-dead-disk.md
