---
id: camera-second-one-moved-far-is-not-believed
title: A second camera moved far since its scan is not believed for hands
status: open
priority: 2
area: camera
files: [crates/lumap-session/src/eyes/trust.rs, crates/lumap-session/src/eyes/handover.rs, crates/lumap-app/src/editor/moved_handover.rs]
depends: [camera-a-second-camera-takes-over-softly]
added: 2026-12-22
---
Seen by reading, not run. The nudge check (`NudgeTracker` in `eyes/trust.rs`) finds a move of up to 12 px. A camera moved further while it was off matches too few patches: `evaluate_nudge` then says neither nudged nor still, and `lost_proof` stays false. `places_hands` lets a camera with a scan map and no quick check through, so such a camera follows hands in a live show and puts the pointer in the wrong place. For up to half a second after it starts, one moved a little is believed too. The guide (docs/rig/several-cameras.md) promises that it has not been moved since.

Done looks like: a second camera places hands only once the nudge check has found it where the scan had it (`still`). A dim show must not refuse a camera that has stood still without saying why in words. A test moves the second camera 40 px while it is off and finds no handover. See whether the main camera needs the same.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
