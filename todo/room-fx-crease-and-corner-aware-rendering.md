---
id: room-fx-crease-and-corner-aware-rendering
title: Make room effects aware of creases, dihedral folds, and corners
status: open
priority: 1
area: looks
files: [crates/lumap-vision/src/room_fx/wonder_kit.rs, crates/lumap-vision/src/room_fx/kintsugi.rs, crates/lumap-vision/src/room_fx/turing_skin.rs, crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-vision/src/room_fx/cobwebs.rs, crates/lumap-vision/src/room_fx/frost.rs, crates/lumap-vision/src/room_fx/arcs.rs, crates/lumap-vision/src/room_fx/blueprint.rs, crates/lumap-vision/src/room_fx/fireflies.rs, crates/lumap-vision/src/room_fx/waterfall.rs, crates/lumap-vision/src/room_fx/room_bends.rs, crates/lumap-vision/src/room_fx/bounce.rs]
depends: []
added: 2026-12-30
---

**What:** Update shared room-FX helpers (`wonder_kit.rs`) and eleven room effects (`kintsugi`, `turing_skin`, `ripples`, `cobwebs`, `frost`, `arcs`, `blueprint`, `fireflies`, `waterfall`, `room_bends`, `bounce`) to read crease, dihedral fold, and corner data from `RoomFields` so light, cracks, frost, cobwebs, ripples, arcs, water, and bouncing objects respond to real room geometry.
**Why the user would notice:** Effects visibly hug real corners, trace wall folds, pool or deflect along structural creases, and anchor cobwebs, arcs, and fireflies to true room edges instead of drifting flat across walls.
**How:**
- Add shared crease, dihedral, and corner sampling/weighting helpers in `wonder_kit.rs`.
- Update `kintsugi.rs`, `turing_skin.rs`, `blueprint.rs`, `frost.rs`, and `cobwebs.rs` to seed, trace, and cling to structural creases and corners.
- Update `ripples.rs`, `arcs.rs`, `fireflies.rs`, `waterfall.rs`, `room_bends.rs`, and `bounce.rs` to deflect, jump, perch, spill, bend, and ricochet using crease and corner geometry while falling back cleanly when a scan has none.
**Done when:** Deterministic unit tests cover crease/corner-driven output for updated effects and confirm graceful fallback on empty or flat `RoomFields`.
**Size:** large. **Value:** 5. **Sure:** 5.

## Docs & ADRs to update

- User documentation pages:
  - `docs/room-effects.md` -- note crease- and corner-aware behavior across the updated effects.
  - `docs/design/room-effects.md` -- document shared `wonder_kit.rs` crease and corner guidance.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- confirm effect copy matches existing glossary entries.
  - Run `cargo xtask docs`, `cargo xtask check-docs`, and `cargo xtask check-site-docs`.
- Architecture Decision Record (ADR): Link to `docs/adr/0023-creases-and-steps-meet-exactly.md` if referenced in design notes.
- Release notes & verification:
  - `CHANGELOG.md` and `tryout/` visual spot-check on a scanned corner with shelves.
