---
id: room-fx-unreached-occluder-clipping-and-ledges
title: Clip Room FX cleanly at unreached occluders and smooth waterfall/snow ledges
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-vision/src/room_fx/snow.rs, crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-vision/src/room_fx/portals.rs, crates/lumap-vision/src/room_fx/frost.rs, crates/lumap-vision/src/room_fx/blueprint.rs, crates/lumap-vision/src/room_fx/lanterns.rs, crates/lumap-vision/src/room_fx/window_light.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
Found in the 2026-12-29 real-scan visual audit across scans `3488-1`, `5b5c-1`, and `2a54-1`.

**What is wrong today.**
- `Waterfall`, `Snowfall`, `Vines`, `Portals`, `Frost`, and `Blueprint` can bleed across dark unreached TV/curtain interiors in real-scan composites.
- On scan `5b5c-1`, `Waterfall` splashes on coarse rectangular stair-step ledges caused by blocky unreached cells instead of following clean rails and smoothed edges.

**Done looks like.**
- Rendered light across these Room FX masks out solid unreached occluder interiors cleanly (`1.0 - fields.unreached_mask.sample(x, y)` or `fields.projectable_at`), stopping cleanly at real TV/curtain/object bezels.
- `Waterfall` and `Snowfall` follow cleaned/smoothed edges and real rails instead of coarse rectangular stair-steps.
- `Blueprint` ignores isolated decode specks.
- Unit tests confirm zero bleed inside a solid unreached TV rectangle.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/design/room-effects.md` (unreached occluder clipping and smoothed ledge flow).
- ADR: none.
