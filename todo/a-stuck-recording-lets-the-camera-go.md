---
id: a-stuck-recording-lets-the-camera-go
title: A recording whose disk was given up lets its camera go
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/alive.rs, crates/lumap-sources/src/recorder/writer.rs]
depends: [a-long-film-is-not-a-dead-disk]
added: 2026-12-22
---
Found in the second reading of a-long-film-is-not-a-dead-disk, 2026-12-22, read from the code.

A writer that was given up may be stuck in its disk for good, and holds the camera's stream twice: in Shared::stream and in the local of Writer::step. So the camera may stay on, its light with it, after the recording was said to be over, until the disk answers or lumap is closed. Have the writer let go of its own before it finishes the film, and empty Shared::stream when the writer is given up (not on the frame loop if dropping a stream can wait).

UI/UX: the camera's light goes out when the recording is over.

Done looks like: a test with the copy held up in which nobody but the test holds the stream once the writer was given up.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
