---
id: a-given-up-copy-is-stopped
title: ffmpeg stops copying a film whose disk was given up
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/record/mod.rs, crates/lumap-sources/src/recorder/alive.rs, crates/lumap-sources/src/recorder/files.rs]
depends: []
added: 2026-12-22
---
Found while writing a-long-film-is-not-a-dead-disk, 2026-12-22, read from the code.

When a recording's disk stops answering while its film is finished, the recorder gives the writer up and says so. The ffmpeg that Encoders::tidy started is not told: if the disk comes back within its own limit it writes on, and Ffmpeg::tidy removes the copy when it fails, after the disk was said to be left alone. Give tidy a Halt, as sound, trim and join have, and raise it when the writer is given up; a copy that was halted is left where it is.

Also there: Killer::kill waits for the lock on the ffmpeg process, which Run::end_unless holds while it waits for a process it has ended. On a disk that hangs that wait may not end, and kill is called on the frame loop.

UI/UX: nothing new to see.

Done looks like: a test in which the writer is given up during tidy sees the halt raised.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, read/a-long-film-is-not-a-dead-disk): Second reading, 2026-12-22: the same for an encoder. Vital::look ends one encoder by force a recording. If that writer then moves to the next folder and sticks there as well, it is given up, but its second ffmpeg is not ended; it ends by itself when the writer comes back and lets go of its pipe.
