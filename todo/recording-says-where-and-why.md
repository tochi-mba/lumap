---
id: recording-says-where-and-why
title: Recording: it says where the film is, why it could not start, and closing does not look like a hang
status: open
priority: 2
area: record
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Every 'Record now' says to wake a phone, also with a USB webcam (record/app.rs 385), and the pill says 'waiting for the camera' while encoders are tried for up to 20 s each. An unwritable recordings folder is passed over silently, only logged (recorder/writer.rs 515), and the result names the file, not the folder (writer.rs 120). Closing during a recording is a status line only, up to two minutes, a second click is cancelled again, no 'close now' (record/app.rs 513, 21, 528). A failed automatic recording leaves no pill; the go-live check ignores setlist-ticked shows (readiness.rs 355); no free-space check before a show; the 4 GB limit splits the film across folders once; ffmpeg errors are jargon; /record/active stays on through 'adding the music'. Done: words fit the camera in use; the folder problem is said with Choose another; closing shows a window with progress and 'Close now, keep what there is'; 'Show the film' opens its folder; free space is checked at go-live.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
