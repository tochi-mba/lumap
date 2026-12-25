---
id: room-edges-judged-on-the-wall
title: See the room's edges lit on the real wall, and mark which ones were right
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-vision/src/room_features/evidence.rs]
depends: []
added: 2026-12-15
---
The finder is measured on drawn rooms only (docs/plans/one-scan.md, Edges worth lighting). On 23 saved scans it offers 6 edges each, and nobody has checked them against the rooms. Do: scan the real room, press All on in Light on the room's edges, and photograph the wall through the camera. Count the lit edges that are real, the ones that are not, and how far the light misses each end. Done when the counts are in one-scan.md and the limits in evidence.rs (STEP, the six offered) are kept or changed because of them.

## Docs & ADRs to update

- User documentation pages:
  - `docs/plans/one-scan.md` -- already named in task; update behavior and examples to match final code.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, crew-four): Waits on the real rig: the whole task is a count on the real wall (scan, All on, photograph, count true and false edges and how far the light misses each end). No code comes first. Also: only STEP (3.2) is in room_features/evidence.rs; the six offered first is SURE in room_features/mod.rs, beside MORE.
