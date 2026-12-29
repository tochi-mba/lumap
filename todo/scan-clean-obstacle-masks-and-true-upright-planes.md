---
id: scan-clean-obstacle-masks-and-true-upright-planes
title: Clean obstacle cutout masks and preserve true upright planes at steep projector roll
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_model/cuts.rs, crates/lumap-session/src/scan/map_room_cutouts.rs, crates/lumap-session/src/outline_surface/shape.rs, crates/lumap-session/src/outline_surface/shape_tests.rs]
depends: [room-fields-clean-occluder-geometry]
added: 2026-12-29
---
Applies lessons from the 2026-12-29 real-scan Room FX audit directly to post-scan surface fitting and cutouts.

**What is wrong today.**
- Raw dark-obstacle / unreached masks contain tiny isolated decode specks and internal holes inside TV screens, causing noisy or fragmented cutout masks.
- `outline_surface::shape::on_its_plane` calls `normalize_top_edge` after placing physical `[TL, TR, BR, BL]` corners from `e_level` / `e_down`; at steep projector roll (`> 35 deg` or tall narrow doors), `normalize_top_edge` can rotate to the smallest screen-Y edge instead of preserving physical room-up.

**Done looks like.**
- `cuts.rs` / `map_room_cutouts.rs` filter isolated obstacle specks and fill small enclosed holes so TVs/objects produce one clean solid cutout mask with zero noisy specks (reusing `room_fields::clean_unreached_mask` or a shared helper).
- `shape.rs::on_its_plane` preserves physical room-up from `face.e_level` / `face.e_down` even at `+/- 35 deg` projector roll and on tall narrow doors.
- Tests prove upright `"LUMAP"` text and `< 1 deg` tilt at `+/- 35 deg` roll and on a tall narrow door, plus solid cutout generation on a TV with an internal reflection hole.

**Owner decision.** none.

## Docs & ADRs to update

- `docs/rig/scan.md` (clean obstacle cutouts and upright level planes at steep roll).
- ADR: none.
