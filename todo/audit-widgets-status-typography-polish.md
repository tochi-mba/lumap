---
id: audit-widgets-status-typography-polish
title: Audit polish -- Fix broken Wall Widgets, StylePack/RoomLight grey slabs, Letters missing glyph bug, and Room-Distance typography
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/widget.rs, crates/lumap-core/src/project/params.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/style_pack.rs, crates/lumap-sources/src/room_light.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-sources/src/timepiece/modern.rs, crates/lumap-sources/src/status/canvas.rs, crates/lumap-sources/src/status/mod.rs, crates/lumap-sources/src/status/orb.rs, crates/lumap-sources/src/live_input/device_status.rs, crates/lumap-sources/src/now_playing/mod.rs, crates/lumap-sources/src/now_playing/render.rs, crates/lumap-sources/src/companion.rs, crates/lumap-app/src/editor/outputs_paint.rs, crates/lumap-app/src/editor/handles_draw.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/panels/steps/content_widgets.rs]
depends: []
added: 2026-12-13
---
Fix every visual, functional, typography, and cache bug uncovered across lumap's widgets, clocks, status panels, banners, and wall text overlays.

What & Why:
- `MoonSun` uses an additive disc for shadow (lighting the moon shadow grey instead of carving a crescent); `Card`/`Editorial` widget styles draw grey `[0.08,0.10,0.14]` rectangular boxes on walls; 6 of 8 `WidgetKind`s (`Countdown`, `MoonSun`, `PhotoFrame`, `QuoteOfDay`, `WeatherLocal`, `TimerPomodoro`) are static/incomplete stubs; `content_widgets.rs` spawns default `"Quiet light..."` text instead of `WidgetConfig::preset`; `ambient_widgets.rs` thumbnails render at `t=0` with blank text.
- `StylePack::RetroLcd`/`InkOnPaper` fill every `a == 0` pixel (turning idle `Notifications`/`NoticeGlow` into solid brown/amber rectangles); `RoomLight` lifts `a > 0` fringes (`+46/255`); `SourceSet::poll_entry` clones cached `Arc<Frame>`s unconditionally twice per frame (defeating `GpuRenderer::source_view`'s `Arc::ptr_eq`); `Widget` is omitted from `StylePack`/`RoomLight`.
- `RoomEffect::Letters` (`letters.rs`) only defines 14 letters (default poem `"THE WALL IS LISTENING TO YOU TONIGHT"` renders `'W'`/`'G'` as `'2'`); `draw_wall_toast` (`outputs_paint.rs:202`) has inverted `.max()` width clamps; `draw_countdown` uses grey-green fill without message wrapping; `DeviceStatus`/`NowPlaying` micro-text overflows/collides at `wide` ratios; `PetSource` breaks its 24 FPS cache predicate.

Changes:
1. Fix `SourceKind::Widget`: replace additive MoonSun shadow with true SDF crescent cutout; replace `Card`/`Editorial` grey slabs with pure-black corner hairlines/accents; add responsive `wide` aspect sizing + `wrap_lines` / `fit_text`; implement real `Countdown` (`target_date` diff), real `MoonSun` (`lumap_core::sun`), multi-photo crossfading `PhotoFrame` with aspect fit, daily-rotating `QuoteOfDay`, Start/Pause/Reset work/break `TimerPomodoro`, clean `TodoList`, editable `WeatherLocal`, Phone Remote MessageBoard route (`lumap-control/src/web/routes.rs`), preset seeding in `content_widgets.rs`, legible thumbnails in `ambient_widgets.rs`, multiline `TextEdit`s, and OSC/MIDI params.
2. Fix `StylePack`, `RoomLight` & Notification pipeline: pass `PackStyle` & `LightAdaptation` natively to all 6 widget families (`Widget` included!) preserving pure-black transparent backgrounds & album/photo/warning colors; eliminate unconditional cached `Frame` cloning in `SourceSet::poll_entry`; forward OSC `/notify` & Phone `Notify` to `live_input::notices::push()`; add `"Send test notification"` button and sync `NoticeGlow` timing with `Notifications`.
3. Typography & Efficiency: complete A-Z/0-9/punct glyphs in `letters.rs`, proportional room-readable HUD font in `arcade/render.rs`, fix `.max()` -> `.min()` toast clamp & pure-black wrapped countdown (`outputs_paint.rs`), clamp `draw_identify` (`handles_draw.rs`), implement real surface flash for `RuleAction::FlashSurface`, reusable scratch buffers in `status/Canvas::text`, `fit_text` + scoped `phone_battery` JSON parser in `DeviceStatus`, proportional layout + safe art cache key in `NowPlaying`, centered 12h hours & `wide` `Pulse` & `drop_fine_detail` on `Clock`, pure-black plates in `Companion`, and fix `PetSource`'s broken `last_t` cache check.

Done looks like:
- Zero grey boxes or non-black idle rectangles across all 8 widgets and `Notifications`/`NoticeGlow` under all 6 `StylePack`s + bright `RoomLight`; `SourceSet::poll_at` preserves `Arc::ptr_eq` on unchanged frames; `RoomEffect::Letters` renders A-Z + `0-9` with zero `'2'` fallbacks; all new unit + UI regression tests pass.
