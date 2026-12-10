---
id: opt-undo-drags-and-panel-caching
title: Coalesce live drags, share Arc undo snapshots, and eliminate per-frame panel cloning and disk stats
status: open
priority: 2
area: app
files: [crates/lumap-core/src/undo.rs, crates/lumap-app/src/editor/state/ambient.rs, crates/lumap-app/src/editor/state/companion.rs, crates/lumap-app/src/editor/state/mod.rs, crates/lumap-app/src/editor/panels/steps/soundtrack.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/companion_canvas.rs, crates/lumap-app/src/editor/thumbs.rs]
depends: []
added: 2026-12-10
---
Switch History to VecDeque with Arc<Project> snapshots so undo stops copying full projects twice per edit. Fix edit_ambient_live to skip reopening unchanged OWN_SOURCEs and defer synchronous fsync autosaves during drags; add coalescing companion and game live edits. Cache track/recent is_file checks, scan::surface::seen warnings, today_sun, LUMAP_CLOCK_TIME, and 48x27 SafeMap textures; remove upfront panel clones and double search passes; switch thumbnails and camera previews to TextureHandle::set.
