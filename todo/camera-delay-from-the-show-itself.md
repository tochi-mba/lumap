---
id: camera-delay-from-the-show-itself
title: Work out a camera's delay from the show itself, safely
status: open
priority: 3
area: vision
files: [crates/lumap-vision/src/expect.rs, crates/lumap-session/src/vision.rs, crates/lumap-session/src/vision_clock.rs]
depends: []
added: 2026-12-22
---
Expect (lumap-vision expect.rs) can fit how late a camera is from the pictures, but the camera's worker has it off (only_told, set in run() of lumap-session vision.rs). Until 2026-12-22 it was off by accident: every feed sent a fresh copy of the scan, which cleared the history it needs.

What must be true before it is on, found by reading and by a small Python copy of the fit, not by running lumap: 1. A measured delay wins over a fitted one: today set_scan ignores a new measurement once anything was fitted, though resolve_delay ranks Scan above Expect. 2. A person walking past a repeating look must not move it: in the copy a delay of 0.15 s went to about 4.2 s with a look that repeats every 2 or 4 s, and stayed there. 3. It must not answer from the first seconds: at 2.0 s of overlap only delays near 0 are scored, there is no runner-up to compare with, and the best is believed. 4. A change of delay must not stop the detectors' clock: next_detector_secs holds still until the pictures catch up, so a jump of 4 s stops hand, shadow and light timing for 4 s, and taken_secs goes back, which lifts the pen.

Done looks like: tests in expect.rs for each of the four, then only_told goes, and on the rig a camera with no measured delay is found within 0.1 s while somebody walks about.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
