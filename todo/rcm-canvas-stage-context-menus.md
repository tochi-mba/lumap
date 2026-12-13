---
id: rcm-canvas-stage-context-menus
title: Add right-click context menus for Canvas surfaces, corners/masks, empty canvas, and Stage projectors
status: open
priority: 2
area: canvas
files: [crates/lumap-app/src/editor/canvas/mod.rs, crates/lumap-app/src/editor/canvas/interaction.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-app/src/editor/panels/steps/map_actions.rs]
depends: []
added: 2026-12-13
---
Make right-click work everywhere on the main Canvas and Stage Layout, matching what `docs/manual.md:41` promises ("right-click a tree item or the canvas for the same actions").

What & Why:
- Currently `surface_context_menu` only fires from the Layers outliner (`outliner.rs`), NOT when right-clicking a surface, warp corner, mask vertex, empty canvas, or Stage projector tile.
- Switching coordinate spaces, adding surfaces/masks/pins, aligning corners, resetting warps, or snapping a projector onto a display currently forces trips to the sidebars.

Changes:
1. On Canvas (`Output Space` & `Room Camera Space`):
   - **Surface hit** (unselected right-click selects the surface cleanly without losing multi-selection if already in it): reuse `surface_context_menu` plus quick warp ops (`Convert Bezier <-> Quad`, `Match source aspect`, `Square to object`, `Reset warp`, `Look closer`, `Check alignment`).
   - **Corner / Bezier handle / Mask vertex hit**: quick handle menu (`Reset corner`, `Snap corner to room edge`, `Delete mask point`, `Toggle subtract mask`, `Pin this corner`).
   - **Empty canvas space hit**: `+ Add surface here`, `+ Pick surface (Magic Wand)`, `Paste surface`, `Toggle Grid / Snap / Found / Unreached`, `Switch space (Output / Room Camera / Stage)`, `Fit view`.
2. On Stage Layout (`stage.rs`):
   - **Projector rect hit**: `Open / close window`, `Identify projector`, `Assign display...`, `Scan this projector`, `Suggest blends`, `Toggle on in show mode`.
   - **Empty stage space hit**: `+ Add projector`, `One projector per display`, `Auto-suggest blends`, `Fit stage`.

Done looks like:
- `egui_kittest` tests verify secondary-click (RCM) on a canvas surface, empty canvas, and stage projector open clean menus and execute real undoable edits (`Reset warp`, `+ surface`, `Identify`, etc.).
