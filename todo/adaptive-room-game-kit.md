---
id: adaptive-room-game-kit
title: Precomputed room layout graph, auto-fallback queries, and 4-room test fixtures for adaptive Unity and Godot games
status: open
priority: 2
area: game
files: [crates/lumap-core/src/game/mod.rs, crates/lumap-session/src/state/game_dev.rs, docs/developers/game-kit.md]
depends: []
added: 2026-12-18
---
Every bedroom and living room has a different projector count, wall aspect ratio, doorway, and shelf layout. Giving game developers a precomputed room layout graph in `stage.json` plus a bundled simulator pack of synthetic room fixtures lets one Unity or Godot game adapt cleanly to *any* room automatically without every developer reinventing surface sorting or owning four rooms to test against.

The plan: Extend `stage.json` v2 with additive layout metadata and ship drop-in adaptive helpers plus 4 synthetic room fixtures in every Complete Game Kit export.

**What:**
1. **Room Layout Graph in `stage.json` v2 (`#[serde(default)]`, backward compatible):**
   - Precompute `layout_profile`: `primary_surface` (largest clean mapped wall), left-to-right ordered `surface_order`, adjacent surface pairs (`neighbors` where edges come close on the stage), `best_hud_spot`, `has_door`, `has_ledges`, and `minimum_viable_room` (`single_wall` vs `multi_surface`).
2. **Adaptive Unity (`LumapStage.cs`) & Godot (`lumap_stage.gd`) query helpers:**
   - One-call helpers `GetPrimarySurface()`, `GetSurfacesLeftToRight()`, `FindByRoleOrFallback("door")`, `GetBestHudPosition()`, and `GenerateLedgeColliders()` so indie games gracefully fall back to virtual doors/platforms when a player only mapped one plain wall.
3. **Bundled 4-Room Simulator Fixtures in Complete Game Kit:**
   - Export `fixtures/` containing `single-wall-bedroom.stage.json`, `l-corner-desk.stage.json`, `wall-door-and-shelf.stage.json`, and `wide-dual-projector.stage.json` so devs can test room adaptation inside the editor in one click.

**Files:** `crates/lumap-core/src/game/mod.rs`, `crates/lumap-session/src/state/game_dev.rs`, `docs/developers/game-kit.md`.

**Needs:** Nothing (`stage.json` v2 + `Auto-sync stage.json` already exist).

**Done when:** Unit tests verify deterministic layout graph extraction (primary surface, left-to-right ordering, neighbor graph, 1-wall fallback), valid export of all 4 synthetic `stage.json` fixtures in complete kit exports, and updated `docs/developers/game-kit.md` documentation.
