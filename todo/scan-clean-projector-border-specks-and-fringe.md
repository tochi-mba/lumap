---
id: scan-clean-projector-border-specks-and-fringe
title: Clean projector border specks, internal holes, and decode fringe before room fields
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/room_fields/clean_mask.rs, crates/lumap-vision/src/room_fields/mod.rs, crates/lumap-vision/src/correspondence.rs, crates/lumap-app/src/editor/wall_sim_paint.rs]
depends: []
added: 2026-12-30
---

**What:** Clean raw scan `unreached` masks and projector border decode fringe in `clean_mask.rs`, `room_fields/mod.rs`, `correspondence.rs`, and `wall_sim_paint.rs` before rim extraction, distance fields, and wall-sim rendering.
**Why the user would notice:** Stray single-pixel specks, tiny glare holes inside real occluders, and ragged fringe right along the projector's border no longer trigger false outlines, broken rims, or glowing border artifacts in room effects.
**How:**
- Filter isolated small unreached specks, fill small enclosed reached holes inside occluders, and trim 1-pixel stair-step spikes/indents in `room_fields/clean_mask.rs` while keeping axis-aligned shapes intact.
- Run the cleanup pass inside `room_fields/mod.rs` before computing unreached rims and distance fields, and tighten projector border fringe handling in `correspondence.rs`.
- Keep wall-simulation painting in `wall_sim_paint.rs` aligned with the cleaned border and mask geometry.
**Done when:** Unit tests cover speck removal, internal hole filling, tiny-frame preservation, axis-aligned rectangle preservation, and clean projector border handling without false rims.
**Size:** medium. **Value:** 4. **Sure:** 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan-details.md` -- note automatic cleanup of small decode specks, glare holes, and border fringe.
  - `docs/rig/alignment.md` -- clarify how projector reach borders avoid false edges.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- verify no new jargon was introduced.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): No new ADR required unless cleanup thresholds become user-configurable.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` spot-check on a noisy wall scan for speck-free rims and borders.
