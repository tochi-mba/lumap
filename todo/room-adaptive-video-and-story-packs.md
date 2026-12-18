---
id: room-adaptive-video-and-story-packs
title: Room-Adaptive Story Packs so visual shows and films fit any bedroom or stage automatically
status: open
priority: 1
area: library
files: [crates/lumap-core/src/game/stage_v2.rs, crates/lumap-session/src/state/stage.rs, crates/lumap-app/src/editor/stage.rs]
depends: [creator-film-kit-export-for-blender-and-nle]
added: 2026-12-18
---

Game developers using lumap's Game Kit (`crates/lumap-core/src/game/stage_v2.rs`) can read semantic surface roles (`wall`, `door`, `portal`, `table`, `pillar`) so one game adapts to any room. Video artists, VJ pack makers, and storytellers do NOT have that yet -- today a mapped film or VJ show only fits the exact surface IDs of the room it was built on!

Extend semantic surface roles and adaptive fitting to **Room-Adaptive Story Packs (`story.json` / `.lumap-story`)** so a VJ show, music visualizer, or animated short film works out of the box in ANY user's room:

1. Semantic Story Role taxonomy & Pack manifest (`story.json`, pure structs in `lumap-core`):
   - Define standard creator surface roles (backward-compatible extension of `SURFACE_ROLES` / `infer_surface_role`):
     * `hero_wall` (primary big flat canvas for characters, lyric heroes, scenes)
     * `portal` / `doorway` (recessed doorway/hallway or deep frame for 3D depth portals & emerging creatures)
     * `door_upper`, `door_lower` (inset panels / secondary vertical frames)
     * `ledge` / `table` (horizontal counter/desk edge for bouncing particles, equalizers, sitting/shuffling characters)
     * `header` / `arch` (wide narrow lintel/transom/ceiling strip for lyric tickers & progress bars)
     * `side_wall` / `pillar` (companion wall / secondary view)
     * `accent` / `lamp` (small highlight zone: shade, switch, lamp)
     * `whole_room` (full-projector ambient / edge chase / atmospheric wash)
   - Each clip or visual layer in a `story.json` declares:
     * `target_role` (plus optional `fallback_roles` list, e.g. `["portal", "hero_wall"]`)
     * `fit`: `cover | contain | anchor_bottom | anchor_top | tile` (so characters standing on a ledge keep feet anchored cleanly regardless of surface aspect ratio!)
     * `safe_rect`: normalized safe inset `[x, y, w, h]` so faces and hero words never get cropped on narrower walls!
     * `timing`: optional song cues / beat sync / sections / lyric triggers.

2. Pure **Room-Adapter Solver** (in `lumap-core`, heavily unit-tested across diverse room layouts):
   - Given ANY scanned room's surfaces (`Project::surfaces` + their semantic roles, pixel areas, aspect ratios, and `StageFeature` / `SafeMap` bounds):
     * Case A (Rich room -- wall + doors + hallway + ledge + header): binds each Story Pack track 1-to-1 to the best matching surface!
     * Case B (Minimal room -- 1 or 2 walls only, e.g. a plain bedroom wall): NEVER drops hero content silently! Automatically maps `hero_wall` to the biggest well-lit surface, composites `portal` or overlays `header` cleanly into the top band / `ledge` into the bottom band using `crop`/`scale` sub-regions or secondary stacked overlay surfaces, and tells the user clearly what was combined!
     * Case C (Rotated / portrait vs landscape wall): respects `safe_rect` + `fit` mode (`contain` for typography/faces, `cover` for textures, `anchor_bottom` for ledge performers) so text is never mirrored or cut off!

3. Calm **"Load Story Pack" & "How It Fits Your Room" UI** (`editor/stage.rs` / Design Library integration):
   - Users click **Load Story Pack...** (or pick a bundled Story Pack), see a visual **"How this fits your room"** preview table showing `Pack Role -> Your Surface` (with green checkmark `Exact match`, yellow pill `Shared on Left Wall`, or `Skipped (no ledge)`) plus 1-click dropdowns to swap any assignment manually before applying in a single undo step!

4. Quality & invariants:
   - Keep zero `SCHEMA_VERSION` bumps, ASCII `-`/`--` only, files <= 1000 lines, functions < 100 lines.
   - Unit test the Room-Adapter Solver on 4 synthetic room archetypes: (1) full bedroom scan with 10+ surfaces (wall, doors, hall, ledge, arch, lamp), (2) 1-wall apartment, (3) 2-corner angled room, (4) narrow tall closet+door room -- verifying every required story beat/hero layer stays visible and safe-rect-unclipped.

Done: Creators can publish portable `story.json` Room-Adaptive Story Packs, and any lumap user can load one into a completely different room with automatic role fitting, aspect-safe framing, and a clear 1-click preview/override UI.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- note shared stage/role exports or cross-link to Film & Story Kit / Story Packs.
  - `docs/perform/go-live.md` -- creator workflow and Practice Wall preview integration.
  - `docs/get-started/wall-sim.md` -- Practice Wall simulation controls.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - New guide `docs/design/story-packs.md` (+ register in `docs/nav.json` under Design): Semantic roles, Story Pack manifest format, and 'How it fits your room' preview.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-adaptive-video-and-story-packs.md -- capture creator kit / Story Pack manifest schema, semantic role fallback solver guarantees, and SCHEMA_VERSION stability.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
