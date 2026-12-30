---
id: room-fields-clean-occluder-geometry
title: Clean unreached masks and compute smooth multi-radius normals in RoomFields
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fields/clean_mask.rs, crates/lumap-vision/src/room_fields/tests.rs]
depends: []
added: 2026-12-29
---
Found in the 2026-12-29 real-scan visual audit (including the user's close-up of a green Peekaboo creature sitting on a tiny black decode speck on a blank wall in scan `5b5c-1`).

**What is wrong today.**
- Raw `unreached` layers from real scans contain tiny 4 to 40 px decode specks floating on open walls, internal reached holes inside dark TV screens, and 1 px stair-step jaggies.
- `RoomFields::unreached_outward` samples only 8 directions at radii `[2.0, 4.0]`, which quantizes slanted TV/curtain normals.
- Effects lack a single shared helper to confirm a real occluder span behind an edge or snap an anchor straight onto the sharpest edge.

**Done looks like.**
- `clean_unreached_mask(raw: &Gray) -> Gray` removes tiny isolated specks below `((w*h) * 0.002).max(16)` px, fills small internal reached holes enclosed inside occluders below `((w*h) * 0.015)` px, and runs 1-pass 3x3 majority smoothing (keeping synthetic axis-aligned boxes crisp).
- `RoomFields::unreached_outward` uses a 16-direction multi-radius gradient (`[2.0, 5.0, 9.0, 14.0]`).
- `RoomFields` exposes `occluder_span_ok`, `snap_to_edge`, and `projectable_at`.
- Unit tests cover speck removal, TV-hole filling, `< 6 deg` normal accuracy on a 30-degree slanted edge, and `occluder_span_ok` span rejection/acceptance.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/design/room-effects.md` (note cleaned occluder geometry and outward normal calculation).
- ADR: none (internal geometry helpers, no file format or protocol change).
