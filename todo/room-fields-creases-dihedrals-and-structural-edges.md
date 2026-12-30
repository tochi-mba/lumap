---
id: room-fields-creases-dihedrals-and-structural-edges
title: Expose creases, dihedral folds, and structural edges in RoomFields and anchors
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/room/fields.rs]
depends: []
added: 2026-12-30
---

**What:** Compute and expose crease, dihedral fold, and structural edge fields and anchors once per scan in `RoomFields` and `RoomAnchors`, carrying the needed scan layers through `scan/data.rs` and `room/fields.rs` so downstream room effects can query geometry cleanly without parsing raw feature outlines.
**Why the user would notice:** Effects can distinguish true room folds, wall-to-ceiling creases, and standing ledges from painted graphics or noise, grounding light and motion on the real architecture of the room.
**How:**
- Extend `RoomFields` in `room_fields/mod.rs` with crease, dihedral, and structural-edge layers derived from scan evidence and relief while keeping reach-border suppression intact.
- Extend `RoomAnchors` in `room_fields/anchors.rs` to surface crease/fold rails and corner anchors in source pixels, excluding clutter marked dark.
- Thread the underlying scan data from `scan/data.rs` through `room/fields.rs` into `RoomFields::compute`.
**Done when:** Unit tests verify crease, dihedral, and structural-edge extraction, reach-border masking, anchor ordering, and round-tripping through `room/fields.rs`.
**Size:** medium. **Value:** 5. **Sure:** 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- new structural-edge, crease, and dihedral inputs available to effects.
  - `docs/rig/scan-details.md` -- how creases and folds feed room effects.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing terms.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Reference `docs/adr/0023-creases-and-steps-meet-exactly.md` for crease/step field alignment.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` verification note checking room folds and corners in a scanned room.
