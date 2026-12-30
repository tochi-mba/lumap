---
id: scan-surface-edge-refinement-from-room-fields
title: Refine detected plane and surface boundaries with multi-radius normals and edge snapping
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_model/build.rs, crates/lumap-vision/src/room_model/build_tests.rs, crates/lumap-vision/src/room_model/build_facets.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
Applies the edge-snapping, continuity, and sliver-rejection lessons from the 2026-12-29 Room FX audit back to post-scan surface and plane discovery.

**What is wrong today.**
- Noisy unreached/depth cell borders and small specks can create jagged face boundaries, slightly offset edges, or thin low-support sliver fragments.

**Done looks like.**
- `room_model` rejects isolated sliver/speck fragments lacking continuous boundary support and snaps low-noise face edge endpoints consistently along the underlying measured plane/edge transition.
- Regression tests verify noisy specks produce zero phantom faces and slanted/steep TV and curtain edges fit clean flush planes without shifting real clean synthetic rooms.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/rig/scan.md` and `docs/design/whole-room.md`.
- ADR: none.
