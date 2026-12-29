---
id: room-fields-universal-occluder-anchors-for-all-fx
title: Share calibrated occluder anchors and unreached clipping with all built-in and user-made Room FX
status: open
priority: 1
area: looks
files: [crates/lumap-core/src/made/inputs.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fx/fx_kit.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
User feedback on 2026-12-29: calibrated occluder anchoring, speck/hole cleaning, and unreached clipping must not be specific to `Peekaboo`. Every built-in Room FX and every user/developer-made Room FX needs the exact same cleaned, outward-oriented room geometry.

**What is wrong today.**
- `lumap_core::made::inputs::RoomInput` exposes raw `distance` and `relief` without outward normals, projectable masks, occluder masks, or verified anchors.
- `RoomFields` has `occluder_span_ok`, `snap_to_edge`, and `projectable_at`, but lacks one shared `occluder_anchors(radius, max_count)` generator.
- `fx_kit::RoomEdges::new` can include interior unreached pixels, and several built-in effects (`kintsugi`, `fireflies`, `arcs`, `marbles`, `tide`, `topography`, `thunderstorm`, `black_hole`, `laser_sweep`) do not clip consistently against solid unreached occluders.

**Done looks like.**
- `RoomInput::Edges` carries `outward_normal`, `projectable`, and `anchors`, and `RoomInput::Depth` carries `occluders` (documented in `docs/make/`).
- `RoomFields::occluder_anchors(radius, max_count) -> Vec<OccluderAnchor>` returns snapped, outward-oriented anchors from rails, verified peaks, and continuous unreached rims while rejecting specks and internal TV holes.
- `RoomEdges::new` excludes interior unreached pixels (`unreached_mask >= 0.5 && unreached_edges < 0.5`) while keeping rims, and all remaining built-in Room FX clip cleanly via `fields.projectable_at`.
- Unit tests verify speck/hole rejection in `occluder_anchors`, interior exclusion in `RoomEdges`, and zero bleed inside an unreached TV rectangle across `kintsugi`/`fireflies`/`topography`.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/make/index.md`, `docs/make/06-write.md`, `docs/make/07-program.md`.
- `docs/design/room-effects.md`.
- ADR: none (additive input descriptors on `RoomInput`, no show-file schema change).
