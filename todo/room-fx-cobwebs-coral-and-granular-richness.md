---
id: room-fx-cobwebs-coral-and-granular-richness
title: Make Cobwebs, Coral Edge, and Slime Roads rich and anchored on real scans
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/cobwebs.rs, crates/lumap-vision/src/room_fx/coral_edge.rs, crates/lumap-vision/src/room_fx/slime_roads.rs, crates/lumap-vision/src/room_fx/eyes_in_gaps.rs, crates/lumap-vision/src/room_fx/wind_tunnel.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
Found in the 2026-12-29 real-scan visual audit across scans `3488-1`, `5b5c-1`, and `2a54-1`.

**What is wrong today.**
- `Cobwebs` looks crisp in scan `2a54-1`'s valance corner, but is nearly invisible on scans `3488-1` and `5b5c-1`.
- `Coral Edge` produces only one sparse tendril per scan instead of branching along real room edges.
- `Slime Roads` can draw a floating disconnected ring on blank open wall.

**Done looks like.**
- `Cobwebs` discovers corners from both `anchors.corners` and strong rail-endpoint / unreached-rim concave or convex corners, drawing crisp gossamer strands masked against `unreached_mask` and `reach`.
- `Coral Edge` seeds along cleaned `unreached_edges` and strong `anchors.rails()` to grow rich multi-branching coral clipped to projectable wall.
- `Slime Roads` anchors trails to real edges/rails/occluder rims rather than floating disconnected rings on blank wall, and masks `unreached_mask`.
- `Eyes in the Gaps` and `Wind Tunnel` respect cleaned occluder geometry.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/design/room-effects.md` (Cobwebs, Coral Edge, and Slime Roads real-scan behavior).
- ADR: none.
