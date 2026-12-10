---
id: opt-idle-repaint-and-companion-stamp
title: Eliminate idle 60 Hz repaint spinning and fix companion map_stamp rebuild storm
status: open
priority: 1
area: app
files: [crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/live_camera.rs, crates/lumap-app/src/editor/state/mod.rs, crates/lumap-app/src/editor/state/companion.rs, crates/lumap-app/src/editor/scan/data.rs, crates/lumap-sources/src/lib.rs]
depends: []
added: 2026-12-10
---
Fix Companion map_stamp counting all surfaces while rebuild_companion_safe_map counts only visible surfaces, which caused full 60 FPS SafeMap and room_optics rebuilds whenever a surface is hidden. Stop starting GamepadHub on the start page and pace unconnected gamepad checks to 500 ms. Add zero-alloc SourceSet::has_live, gate Editor::show_busy on actual companion motion/speech/tracking, replace uncapped request_repaint calls with paced timers, and eliminate per-frame Vec/HashMap churn in tick, recover::note, update_tick, and ScanStore::sync.
