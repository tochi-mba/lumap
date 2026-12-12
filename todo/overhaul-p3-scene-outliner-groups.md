---
id: overhaul-p3-scene-outliner-groups
title: Build persistent hierarchical Scene Outliner, drag-to-reorder fix, and Z-order hotkeys
status: open
priority: 2
area: map
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p1-undo-reconcile-schema]
added: 2026-12-12
---
Eliminate the 'hard to move things to back and figure out stuff' pain with a proper hierarchical Outliner.

What & Why:
- Layers currently vanish outside Step 2 (`frame.rs:198-236`). `layer_row` (`map.rs:428-535`) only drags on a 12px grip, clips `up`/`down` buttons off the right edge on long names, binds context menus only to `sid`, draws the drop bar above hovered rows even when dragging downward inserts below (`line 521-532`), has no bottom-most drop slot, uses an unlabeled checkbox instead of an eye icon, and has no inline Lock toggle.
- Z-order controls are duplicated across 6 places (including a `-10..10` float slider in `map_inspector.rs:561`) yet have 0 keyboard shortcuts; collision bugs occur in `duplicate_surface`/`add_files`/`add_surface_named`; surfaces cannot be grouped.

Changes:
1. Add persistent `Group` tree nodes to `Project` (with backward-compatible TOML load) and maintain gapless integer ordering per output (removing the float `z` slider and duplicate `Arrange` forward/back buttons).
2. Keep the Scene Outliner (`Output -> Groups -> Surfaces -> Masks/Pins`) accessible across `Design` & `Perform`.
3. Fix `layer_row`: full-row drag, pinned right-edge Eye + Lock icons, truncated middle labels, top-half vs bottom-half drop zones + trailing bottom drop zone, full-row right-click menu, and `Ctrl+]`/`Ctrl+[` (Shift for Front/Back) hotkeys (moving blend gamma to `Alt+]`/`[`).

Done looks like:
- `egui_kittest` tests proving full-row downward drag sends front layer cleanly to bottom (`z=0`), long surface names never clip Eye/Lock controls, and Group hide/lock/reorder works with 1 undo step.
