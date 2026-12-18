---
id: creator-film-kit-export-for-blender-and-nle
title: Export Film & Story Kit for Blender, After Effects, and video editors with 1-click round-trip import
status: open
priority: 1
area: lab
files: [crates/lumap-app/src/editor/panels/steps/game_kit.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-session/src/state/stage.rs]
depends: []
added: 2026-12-18
---

Game developers already get **Export Complete Game Kit...** (`stage.json` + Unity/Godot starter packs + baked warps). Filmmakers, 3D Blender artists, After Effects / DaVinci Resolve / Premiere editors, TouchDesigner users, and AI-video creators currently have NO matching export or import workflow to build a narrative film or animated show against a real scanned room and bring it right back into lumap.

Build **Export Film & Story Kit...** and **Import Creator Film...** cleanly alongside Complete Game Kit:

1. Pure Film Kit exporter (extend `lumap-core`/`lumap-session` export helpers cleanly via `stage.rs` / sibling module if needed):
   - Add **Export Film & Story Kit...** button right beside **Export Complete Game Kit...** in Rig/Design (`game_kit.rs`), writing a clean self-contained folder containing:
     * `film-kit.json`:
       - Output resolutions & projector ids
       - Every mapped surface's `id`, `name`, semantic role, `[TL, TR, BR, BL]` projector corners (both pixel and normalized `0..1`), Bezier control grid if curved, rectified flat wall-plane pixel aspect ratio (e.g. `recommended_tex_size: [width, height]` so artists paint straight rectangles without leaning doors!), blend mode, and optional scanned physical landmarks (`features` like ledges/lips/corners/clutter + `SafeMap` readable text zones)
       - Soundtrack metadata when present: audio filename hint, duration, BPM, beat timestamps, section ranges, and any Lyric / Word-Hit markers.
     * `masks/<surface_id>.png`: clean white-on-black alpha masks at exact output resolution for After Effects / DaVinci / Premiere compositors.
     * `uv-guide.png`: crisp corner-labeled alignment guide (`0:TL 1:TR 2:BR 3:BL`) with interior perspective grids inside every mapped surface so artists immediately spot stretch/rotation in Blender or an NLE!
     * `room-backdrop.png`: darkened/reconstructed projector-space view of the room scan (`photo.png` / camera fallback) so video editors see where the real doorway, ledge, walls, and switches sit behind their timeline!
     * `open_in_blender.py`: zero-dependency Blender 4.x/5.x startup script (`blender --python open_in_blender.py`) that spawns an orthographic/matched projector camera looking at `#000000` black world, creates one textured quad mesh per mapped surface (`left_wall`, `door_upper`, `counter_ledge`, etc.) with exact UV orientation, loads `room-backdrop.png` as a toggleable guide layer, sets FPS to 30, and pre-wires beat/marker timeline markers in Blender's Timeline!
     * `README.txt`: 10-line plain-English guide explaining the `#000000 = unlit wall` rule and how to import back into lumap.

2. 1-click **Import Creator Film / Folder...** round-trip (`editor/stage.rs` / `game_kit.rs`):
   - Lets a user pick either:
     a) A folder of per-surface renders (`<surface_id>.mp4` / `.png` / image sequences), automatically matching each file to its surface id, setting blend modes cleanly, and optionally importing `markers.json` cues if present, OR
     b) A single `1920x1080` master projector-space video/PNG mapped cleanly across whole-room / composite surfaces.
   - Surfaces a crisp summary toast & modal checklist (`Matched 7 surfaces: door_upper.mp4, counter_ledge.mp4...`).

3. Safety & invariants:
   - Never leak camera device names into exported `film-kit.json` or `room-backdrop.png` metadata (strip `scan.toml`'s camera name!).
   - Keep all files <= 1000 lines, functions < 100 lines, ASCII `-`/`--` only, zero `SCHEMA_VERSION` bump.
   - Unit tests validating generated `film-kit.json` schema, mask PNG dimensions, valid Python syntax checks on `open_in_blender.py`, privacy redaction of camera names, and round-trip surface file matching.

Done: Filmmakers and Blender/NLE creators can export a ready-to-animate **Film & Story Kit** (JSON, masks, UV grid, backdrop, Blender setup script, beat/lyric markers) in one click and re-import their finished renders straight onto the room's surfaces.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/game-kit.md` -- note shared stage/role exports or cross-link to Film & Story Kit / Story Packs.
  - `docs/perform/go-live.md` -- creator workflow and Practice Wall preview integration.
  - `docs/get-started/wall-sim.md` -- Practice Wall simulation controls.
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - New guide `docs/developers/film-kit.md` (+ register in `docs/nav.json` under Developers): Film & Story Kit export, masks, Blender script, and offline preview workflow.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-creator-film-kit-export-for-blender-and-nle.md -- capture creator kit / Story Pack manifest schema, semantic role fallback solver guarantees, and SCHEMA_VERSION stability.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
