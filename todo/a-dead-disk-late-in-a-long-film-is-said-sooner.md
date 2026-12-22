---
id: a-dead-disk-late-in-a-long-film-is-said-sooner
title: A disk that dies near the end of a long film's copy is said sooner
status: open
priority: 3
area: record
files: [crates/lumap-sources/src/recorder/alive.rs]
depends: [a-long-film-is-not-a-dead-disk]
added: 2026-12-22
---
Found in the second reading of a-long-film-is-not-a-dead-disk, 2026-12-22, read from the code.

Once nine tenths of a copy are there, room_for lets it be quiet for a second per 2 MB of the whole film. At the 16 Mbit/s of a 1080p film that is as long as the film: 10 minutes for 10 minutes, 3 hours for 3 hours. A disk that dies then is said only after that, and no other recording starts meanwhile. ffmpeg's own limit for the copy is 30 s and the same pace, counted from the start of the copy: past it a copy that has not come back is stuck. Let the quiet end there, or look at whether the system says the copy is written to and wait that long only where it does not.

UI/UX: nothing new to see.

Done looks like: a copy that began long ago and has reached its nine tenths is given up no later than ffmpeg's own limit and 15 s.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
