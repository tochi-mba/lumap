---
id: overhaul-p1-undo-reconcile-schema
title: Centralize post-undo reconciliation, fix undo storms, atomic rewrite_id, and schema v2
status: open
priority: 1
area: core
files: [crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/project/validate.rs, crates/lumap-core/src/project/migrate.rs, crates/lumap-app/src/editor/state/mod.rs, crates/lumap-app/src/editor/state/objects.rs]
depends: [overhaul-p1-command-bus]
added: 2026-12-12
---
Fix post-undo/redo state corruption, noisy undo storms, incomplete cascading renames, and silent schema data loss.

What & Why:
- `Editor::undo()`/`redo()` (`state/mod.rs:871-894`) fail to prune dangling `selection`/`extra_selected`, never call `reload_sources()` (`sources.sync` skips removed/restored sources), and leave `scans`, `open_outputs`, and `companion` stale.
- 9 sites emit 60 Hz undo storms or un-undoable mutations (`map_views.rs:155,288`, `ambient.rs:500`, `companion_ui.rs:90,143`, `handles.rs:362`, batch adds, `objects.rs:845` clearing history, `rules.rs` bypassing history in live mode, un-Arc'd double `Project` clones in `Snapshot` & `SetAmbient`).
- `rename_surface`/`rename_output`/`rename_source` (`project/mod.rs:654-698`) miss `cues`, `midi`, `rules`, `companion`, `viewpoints`, `RoomView.content`, and `Room/Paint/RoomEdges.projector`. `Project::validate()` ignores `rules`, `companion`, `viewpoints`, `soundtrack`, `countdown`, and cue targets. `SCHEMA_VERSION = 1` risks silent field drops on older builds.

Changes:
1. Implement `Editor::reconcile_after_project_change(prev)` invoked by `undo()`, `redo()`, and structural edits; move `CompanionRuntime` UI toggles out of headless `Editor`.
2. Fix all 9 undo-storm/history-clear sites (coalesce arrow nudges, drag/text/color fields, batch multi-adds into 1 command, label all steps, optimize `Snapshot` / `SetAmbient` structural sharing).
3. Implement `Project::rewrite_id(kind, old, new)` covering every cross-reference, expand `Project::validate()` to all domains, and migrate to `SCHEMA_VERSION = 2` with unknown-field preservation.

Done looks like:
- Property tests proving `rename_*` followed by `validate()` always yields 0 errors, undo/redo tests verifying `selection`/`sources`/`scans` consistency, and drag/arrow coalescing tests.
