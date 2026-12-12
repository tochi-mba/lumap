---
id: overhaul-p3-tabbed-surface-inspector
title: Build 3-tab Surface Inspector with inline transport, live configure, and shared-source UI
status: open
priority: 2
area: content
files: [crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-sources/src/lib.rs, crates/lumap-sources/src/sequence.rs]
depends: [overhaul-p3-unified-asset-browser, overhaul-p3-scene-outliner-groups]
added: 2026-12-12
---
Eliminate inspector selection jumps, scroll walls, and live-edit no-ops across source parameters.

What & Why:
- `map_inspector.rs:99-107` `"Edit content settings..."` replaces selection with `Selection::Source`, hiding surface controls; `inspectors.rs:51-74` appends a 2nd copy under a 400-line scroll wall; `source_settings()` omits video/sequence Play/Pause/Scrub transport; shared `look-*` sources silently edit sibling surfaces with zero indicator; `looks::surface_section` is an unsynced duplicate ComboBox.
- `TestPattern` dropdown (`inspectors.rs:281-309`) & `Sequence` FPS slider (`238-246`) are live no-ops (`configure()` is stubbed); `Solid` color drag calls `reload_sources()` every frame; `Pet`/`Illusion` ComboBoxes & `Widget` text boxes leak uncommitted undo; `Notifications`, `Camera`, `Pet`, `Illusion`, `Widget`, `Room::Letters`, and `Relink file` omit essential parameters and bypass `ParamAddress` MIDI learn.

Changes:
1. Build the unified 3-tab Surface Inspector (`Content` | `Transform` | `Masks & Pins`), placing source picker + inline Video/Sequence transport + all parameters inside `Content` with `"Shared by N surfaces -> Make unique"` badge, deleting `Edit content settings...` jump & duplicate `looks::surface_section`.
2. Implement live `configure()` updates on `StaticSource` (`TestPattern`), `SequenceSource` (`fps`), `Solid`, and `Spout` without full `reload_sources()` stalls; fix `Pet`/`Illusion`/`Widget` undo commits.
3. Expose missing params (`Notifications` speed/color/passes/wide, `Camera` device picker, `Image/Video` Relink, `Pet` scale/color/path, `Illusion` pos/color/spin, `Widget` color + file Browse, `Letters` custom text) with `ParamAddress` MIDI learn parity.

Done looks like:
- Tests verifying `TestPattern` and `Sequence` FPS update live frames immediately, `Make unique` splits shared sources without affecting siblings, and `Solid`/`Pet`/`Widget` edits commit 1 undo step.
