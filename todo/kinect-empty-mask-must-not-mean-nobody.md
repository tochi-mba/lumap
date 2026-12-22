---
id: kinect-empty-mask-must-not-mean-nobody
title: Kinect: an idle depth mask must not say the room is empty
status: open
priority: 2
area: vision
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/depth_input.rs]
depends: [kinect-decide-wire-or-say-not-yet]
added: 2026-12-22
---
Audit 2026-12-22. Any depth mask, even an empty one, replaces the webcam's presence and clears cannot_see (vision.rs 870-874), so an idle Kinect makes the room read 'nobody'. A ping alone keeps the last mask alive (depth_input.rs 726-730) and bodies or hands that leave are never removed (703-709), so frozen joints keep going out on OSC. Depth is polled only when the webcam delivers a picture (vision.rs 754, 780), so with no camera the 1.5 s watchdog never fires and its test passes on a timing race. Done: depth and webcam presence are joined, not replaced; data older than the watchdog is dropped, bodies that leave go; the poll runs on its own clock; each has a test with no webcam frame arriving.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
