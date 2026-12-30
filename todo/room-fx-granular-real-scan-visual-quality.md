---
id: room-fx-granular-real-scan-visual-quality
title: Room FX orient outward from real occluders and render smoothly at high resolution
status: open
priority: 2
area: room-fx
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fx/peekaboo.rs, crates/lumap-vision/src/room_fx/peekaboo/creature.rs, crates/lumap-vision/src/room_fx/frost.rs, crates/lumap-vision/src/room_fx/blueprint.rs, crates/lumap-vision/src/room_fx/cobwebs.rs, crates/lumap-vision/src/room_fx/lanterns.rs, crates/lumap-vision/src/room_fx/eyes_in_gaps.rs, crates/lumap-vision/src/room_fx/things_walk.rs, crates/lumap-vision/src/room_fx/coral_edge.rs, crates/lumap-vision/src/room_fx/slime_roads.rs, crates/lumap-vision/src/room_fx/wind_tunnel.rs]
depends: []
added: 2026-12-29
---
Auditing real room scans showed two root causes behind coarse or backwards Room FX: (1) upright and unreached edges could orient normals into dark curtains, TVs, or cast shadows instead of out onto the open wall, and flat-wall rails with no real occluder could spawn floating Peekaboo creatures; (2) several 160-wide simulation effects used nearest-neighbor upsampling that looked blocky on larger frames.

Add outward normal disambiguation (`unreached_outward`, `side_openness`, `side_occluder`, `orient_outward`, `has_occluder_behind`) in `RoomFields` with a majority-vote rail flip pass in `RoomFields::compute()`, require real occluders and headroom in Peekaboo with foreground relief clipping and rim-safe paws, orient Frost, Blueprint, Cobwebs, and Lanterns cleanly against unreached/clutter/reach masks, switch the five 160-wide granular effects to zero-allocation bilinear upsampling, and add a `real_scan_room_fx` diagnostic example that renders geometry overlays and live Room FX composites onto real scans.

Done: unit tests cover inverted curtain normals, unreached outward orientation, flat-wall rejection, and bilinear upsampling; live renders on real scans confirm creatures peek out onto open walls instead of into occluders.

## Docs & ADRs to update

- User documentation pages: N/A (visual quality and geometry accuracy improvement within existing Room FX).
- UI copy, glossary & validation: N/A.
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: rendered contact sheets live in `lumap visuals/room-fx-real-scans/`.
