---
id: first-light-finds-a-door-that-is-not-white
title: First light's own test finds a brown door on grainy plaster
status: open
priority: 3
area: vision
files: [crates/lumap-app/src/editor/ui_tests/first_light_tests.rs]
depends: []
added: 2026-12-22
---
Found 2026-12-22 by the reader of the test fixers' changes. To make two First light UI tests pass, their fixture's door was changed from brown to white (by reading, only the pick-a-thing test needs the door found; and that the finder misses the brown door is the fixer's claim, not yet checked by anyone else: check it first): fair, because the fixture injects the door while the re-read of the room runs the real finder, but it leaves untested whether the real finder finds a brown door on grainy plaster, which is what most doors on most walls are. Done looks like: a test (in lumap-vision, where the finder lives, on a drawn room; or the UI test with a second fixture) in which a brown door on a wall with plaster grain is found and offered (the finder itself says only Flat face, Object or Round; the word door came from the fixture); if the finder cannot find it today, that is a fault of the finder and gets its own to-do with the picture that fails. The finder is the fourth crew's (people, camera and scan): tell them when taking this.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.

Note (2026-12-22, crew4-first-light-finds-a-door-that-is-not-white): Written 2026-12-22, not built or run: see docs/plans/untested/first-light-finds-a-door-that-is-not-white.md
