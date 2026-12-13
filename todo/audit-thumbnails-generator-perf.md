---
id: audit-thumbnails-generator-perf
title: Audit polish -- Fix phase jumps on live speed edits, Generator hot-path allocations, and blank/aliased Content thumbnails
status: open
priority: 2
area: perf
files: [crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/illusions.rs, crates/lumap-sources/src/room_edges.rs, crates/lumap-sources/src/live_input/spout.rs, crates/lumap-core/src/project/params.rs, crates/lumap-app/src/editor/thumbs.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_previews.rs, crates/lumap-app/src/editor/panels/steps/content_widgets.rs]
depends: []
added: 2026-12-13
---
Eliminate animation jumps when tweaking live speeds, remove megabyte-per-frame scratch allocations in Generators, and fix every blank/stale/aliased thumbnail in Content Library and inspectors.

What & Why:
- `GeneratorSource::frame` (`generator/mod.rs:269`), `RoomEdgesSource` (`room_edges.rs:61`), and `IllusionSource` compute `t * speed` directly from show time, teleporting visuals by hundreds of seconds if speed is edited mid-show.
- Every generator allocates fresh 256 KB frames via `Frame::from_fn_shared` (`Frame::from_fn_shared_into` is unused!); `KineticColumn` allocates 1.57 MB/frame (~110 MB/s at 60 FPS) and `Stars` allocates 512 KB/frame; `SpoutReceiver` cache stays stale when switching live senders (`SourceSet::sync:405` skips `cache.remove`).
- Library thumbnails for `Notifications` and `NoticeGlow` render completely blank transparent rectangles (`content_widgets.rs:191-218`); Eco mode (`pause_previews = true`) permanently leaves tiles 4..45 blank black in `content.rs:795-799`; `look_preview` bypasses `scenes.rs` cache and squashes portrait scenes; `thumbs.rs:67-72` drops static `TestPattern` switches within 250 ms and aliases `Grid`/`Clock` via nearest-stride downscaling.

Changes:
1. Phase continuity, Params & Cache fixes:
   - Replace `t * speed` with integrated `phase += (t - last_t) * speed` across `GeneratorSource`, `RoomEdgesSource`, and `IllusionSource`.
   - Expose `/source/<id>/color/{r,g,b,a}` for `Generator` and `Solid` in `lumap-core/src/project/params.rs`.
   - Clear `self.cache.remove(&s.id)` in `SourceSet::sync` when a live `Spout` sender changes.
2. Zero-Churn Generator Buffers:
   - Wire `Frame::from_fn_shared_into` in `GeneratorSource` (reusing buffers via `Arc::get_mut` when unshared or 2-slot ring); refactor `KineticColumn` and `Stars` to reuse scratch buffers / local bounding-box splats (eliminating ~1.83 MB/frame heap churn).
3. Thumbnail Pipeline Polish:
   - Render showcase sample previews (mid-sweep banner, glowing ring, sample 84% status & track card) for `Notifications`/`NoticeGlow`/`DeviceStatus`/`NowPlaying` tiles in `content_widgets.rs`.
   - In `content.rs:795-799`, continue ticking visible uncached thumbnails until every visible tile has a rendered preview even when `pause_previews` is `true`.
   - Render `look_preview` at aspect-matched box resolution without double-downscaling; in `thumbs.rs`, bypass the 250 ms live throttle for static sources (`is_live == false`), use box/2x2 downscaling, and expand `frame_fingerprint` to 16 stratified samples.

Done looks like:
- Changing `Generator` speed at `t = 120.0` advances smoothly without frame teleport; `WidgetPreset::ALL` shows >5% lit showcase pixels on all 16 library tiles (`content_tests.rs`); Look Library populates all visible thumbnails in Eco mode without mouse movement; rapid `TestPattern` switches update thumbnails immediately; benchmarks/tests confirm zero `KineticColumn`/`Stars` mega-allocations.
