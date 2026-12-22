---
id: a-turned-camera-blocks-the-beam-in-the-same-frame
title: A camera turned since its scan blocks the beam in the same frame, every time
status: open
priority: 1
area: camera
files: [crates/lumap-app/src/editor/ui_tests/beam_tests.rs]
depends: []
added: 2026-12-22
---
Seen once by the fourth crew's lane in a whole-workspace run under load (6353 tests, Linux): editor::ui_tests::beam_tests::a_camera_turned_since_its_scan_or_held_off_lets_no_light_through failed at its mirror step: one frame after the camera's picture was mirrored the beam still let light through at the middle. It passed in 18 runs alone and in two other whole runs, and nothing near beams had changed. Either the test's one step is too short for the worker, or there is a real frame in which a turned camera's old mask still passes light, which would be light on a person. Wanted: find which, with the worker slowed in a test; if it is real, the beam goes dark in the very frame the view changes. Done: a test that holds the worker back and still sees no light.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
