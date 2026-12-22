---
id: sighting-limits-from-real-pictures
title: Set the limits of the does-it-see-the-wall check from recorded pictures of real rooms
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/sighting/follow.rs, crates/lumap-vision/src/sighting/place.rs, crates/lumap-vision/src/sighting/tests.rs]
depends: []
added: 2026-12-15
---
The check (crates/lumap-vision/src/sighting/) was built and tested with made-up pictures only. Wanted: pictures of real rooms taken while the patchwork runs (a phone and a webcam, facing the wall and the sofa, at night and in daylight, with a television on), and FOLLOWS, EACH, FITS, CLEARLY and FLOOR set from them. Also run the ignored test ten_thousand_rooms_without_a_false_yes once. Done when the limits are written down with the pictures they came from, and on the rig a phone turned to the sofa reads Does not see it and one turned back reads Sees all of it.

Note (2026-12-15, todos/camera): The edge limit SHARP was set from 300 made-up rooms: light thrown back 0.62 at most; 4 of 150 blurred projections were lower and 14 had too few edges in view, so they read cannot tell. Real blurred pictures should settle it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/rig/scan-daylight.md` -- bright-room / direct-light scan behavior.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew-four): Waits on the real rig: the limits are to be set from pictures of real rooms with the patchwork running (timed frames, phone and webcam, wall and sofa, night and daylight, a television on, some blurred). None are in the repository and no code saves such frames. The lane can run the ignored ten_thousand_rooms_without_a_false_yes any time (about an hour, release). FLOOR is in sighting/mod.rs, missing from files.
