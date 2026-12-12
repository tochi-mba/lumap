---
id: overhaul-p0-perf-frame-cache
title: Eliminate 64ms per-frame panel cache misses, pixel loops and UI disk I/O
status: open
priority: 1
area: perf
files: [crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/state/mod.rs, crates/lumap-app/src/editor/pace.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/panels/steps/content_features.rs]
depends: []
added: 2026-12-12
---
Fix the primary CPU/JSON bottlenecks causing `slowest part: panels (64 ms)` and false `< 20 fps` scan refusals.

What & Why:
- `frame.rs:154,317,375` unconditionally calls `editor.invalidate_frame_scenes()` every frame, causing 100% cache miss in `outputs::show_output_windows` AND setting `remote_dirty = true` at 60 Hz (`state/mod.rs:500-505`), bypassing Phone Remote's 0.25s throttle (`state/control.rs:404-410`).
- `ambient_widgets.rs:40-96,155` (`check_widget_surface_spot`) scans up to 2M correspondence pixels every frame on Step 4 Room.
- `content_features.rs:121-177` (`best_text_hint`) uses `.or_else(...)`, causing `None` results to miss cache and rescan every surface every frame.
- `live_camera.rs:679-701` (`RoomColour::from_rgba_slice`), `steps/camera.rs:548` (`footprint`), `ambient_inspectors.rs:202` (`suggest_text_bands`), `top_bar` width hysteresis (`shell.rs:158-162`), and UI disk reads (`dialogs.rs:15`, `assistant.rs:130`, `readiness.rs:418`, `companion_ui.rs:174`, `widget.rs:25-59`) run on the UI thread every frame.
- `pace.rs:258-281` (`Pace::slow_for_scan`) triggers on idle egui wait FPS (`waiting_ms` dominating) instead of active `working_ms`.

Changes:
1. Remove unconditional `invalidate_frame_scenes()` calls; invalidate only on actual state mutations and decouple `remote_dirty` from scene cache resets.
2. Cache `check_widget_surface_spot`, `best_text_hint` (including `None`), `RoomColour::from_rgba_slice`, `scan.map.footprint()`, and `suggest_text_bands` by `(scan_ptr, revision/warp_hash)`.
3. Move file metadata checks, `load_notes`, `preflight_music().is_file()`, avatar image decode, and `maybe_autosave` disk `sync_all()` off per-frame UI code paths.
4. Fix `Pace::slow_for_scan()` to evaluate active `working_ms` and split `Part::Panels` vs `Part::Canvas` vs `Part::Actions` in `pace.rs`.

Done looks like:
- Tests verifying `frame_scenes` cache reuse between `editor_frame` and `outputs`, zero `RemoteState` republishes on idle frames, cached `None` hits in `best_text_hint`, and `Pace::slow_for_scan` passing when editor is idle.
