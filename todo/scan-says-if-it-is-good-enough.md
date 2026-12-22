---
id: scan-says-if-it-is-good-enough
title: Scan: it gives a verdict, the numbers, and says when the camera moved during it
status: open
priority: 1
area: scan
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. The only floor is 2 % decoded (scan/workers.rs 232); '6% seen' looks the same as 95 % (panels/scan/done.rs 771), while the assistant has a 15 % limit the person does not (assistant_tools.rs 66). The closing check and suspect pairs for a camera that moved during the scan are logged and stored but nothing in the app reads them (scan/verify.rs 408-415, 489; scan/story.rs 178, 193). The lens residual rms_after, share decoded, contrast and the error map never reach the screen; the plus-minus px line goes when the scan ends (scan/data.rs 171, panels/scan/studio.rs 362, meters.rs 63). A low-resolution or soft camera, the known cause of bad phone and action-camera scans, is said only in a hover and as 'refocus' (meters.rs 147, spots.rs 70); the promised scan time is about half the measured one (how_long.rs). Done: Good / Usable / Scan again with the one thing to change, in words; 'the camera moved, scan again' when the closing check fails; a Details fold with the numbers and the error map; a camera with too few pixels on the wall is told before the scan; the time promise is the measured one.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
