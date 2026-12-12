---
id: overhaul-p3-unified-asset-browser
title: Unify Asset Browser (all 16 Widgets, Room FX, Mote Pet & 3D Illusions) and click/drag parity
status: open
priority: 2
area: content
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_widgets.rs, crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/looks.rs]
depends: [overhaul-p2-five-workspace-shell]
added: 2026-12-12
---
Fix Content Library taxonomy contradictions, unreachable sources, and broken drag-and-drop semantics.

What & Why:
- `content.rs` splits Widgets between Step 3 (`WidgetPreset::ALL`) and Step 4 (`WidgetKind::ALL`), hides `Mote Pet` & 3D `Illusion` (`0` GUI creation entries!), dumps internal `look-*`/`grid` sources into `Your media`, reorders `Room effects` from bottom to top when a scan completes, duplicates media/Spout/clock buttons, makes clicking `+ generator` vs `+ clock` vs tiles behave inconsistently, includes `Tile::Camera` inside `Room-aware effects`, and mis-routes dragging `Tile::Room(Snow)` onto a warped surface quad (`content.rs:881`) instead of whole-room mapping.

Changes:
1. Reorganize into stable non-reordering tabs: `All`, `Looks` (47), `Widgets` (all 16 unified across regular & Ambient), `Room FX` (Room + Paint + RoomView with `WHOLE ROOM` badge & scan prompt), `Creatures & 3D` (adding Mote Pet & 3D Illusion tiles!), `Project Media` (strictly user media), `Patterns & Solids`.
2. Consolidate creation into one `+ Add` header menu and sticky `"Apply to: <target>"` bar.
3. Add Lightform-style `Pick Surface` (Magic Wand over `ScanData` with Tolerance + Edge Trim `-10..+10 px`) in `Design` canvas tools, fix `Tile::Room` drag-and-drop to route through `apply_full_frame_effect` onto the whole projector, move `Tile::Camera` to `Project Media / Live Inputs`, and route all tile/dropdown/feature/roomview edits cleanly through `StageArbiter`.

Done looks like:
- kittests verifying all 16 Widgets, Mote Pet, and 3D Illusion are creatable from GUI, dragging Snow onto canvas adds a full-frame Room FX layer, Magic Wand creates a surface from synthetic scan data, and `Looks` layout never jumps.
