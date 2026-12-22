---
id: blends-measured-per-camera-and-cleared
title: Blends: measured ones know which camera saw what, and go when the overlap goes
status: open
priority: 2
area: scan
files: [crates/lumap-app/src/editor/live_camera.rs, crates/lumap-vision/src/overlap.rs, crates/lumap-render/src/scene.rs, crates/lumap-core/src/project/mod.rs]
depends: []
added: 2026-12-22
---
Audit 2026-12-22. 'Use measured blends' assumes every scan was taken by one camera from one place (live_camera.rs 459; overlap.rs 25 ignores the camera's size) and never clears a blend on an edge that no longer overlaps (overlap.rs 62). 'Suggest blends' guesses 12 % from how Windows has the desktops side by side, not from the wall (lumap-core project/mod.rs 669). Overlap is never found or blended by itself (frame.rs 962 is the only caller), and a neighbour that is unplugged leaves its dark ramp on the one still lit (scene.rs 167). See also todo/scan-sets-up-several-projectors.md (later). Done: scans from different cameras or sizes are refused with words or brought into one frame through the shared projector; an edge with no overlap has its blend taken off (one undo); a ramp is lifted while the neighbour's output is off; after a scan of two overlapping projectors the blend is offered without being asked for.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
