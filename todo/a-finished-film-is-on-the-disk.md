---
id: a-finished-film-is-on-the-disk
title: A recording's part file goes only once the finished film is really on the disk
status: open
priority: 2
area: record
files: [crates/lumap-sources/src/recorder/files.rs, crates/lumap-sources/src/recorder/sound.rs]
depends: [a-long-film-is-not-a-dead-disk]
added: 2026-12-22
---
Found by the third reading of recorder-leftovers-are-its-own, 2026-12-22, read from the code.

`files::finish` and `files::leftovers` remove the part file as soon as ffmpeg ended well and the finished film has a size. Nothing asks the system to write the film out (`File::sync_all`), so if the power goes in the seconds after a show, the removal can reach the disk and the film not: both are lost. `sound::lay` replaces the silent film by the one with music in the same way.

Wanted: the new film is opened for writing and `sync_all` is called before the old one is removed or replaced; if that fails the old one stays. On a slow USB stick this takes as long as the film is big, on the thread that finishes the take, so first a slow finish must not be called a dead disk (the to-do this one waits for).

UI/UX: nothing new to see; "REC finishing" may stay a little longer.

Done looks like: a test in which writing out fails keeps the part file and the silent film.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-afa7dae387120f002): sync_all is one silent step that may take longer than 15 s: begin it with Alive::step_for (recorder/alive.rs) and the film's size at 2 MB a second, or a slow stick is called dead.
