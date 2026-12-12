---
id: overhaul-p5-unified-notices-widgets
title: Unify OS/Webhook notification pipelines and finish all SourceKind::Widget renderers & StylePack wiring
status: open
priority: 2
area: ambient
files: [crates/lumap-sources/src/live_input/notices.rs, crates/lumap-sources/src/widget.rs, crates/lumap-sources/src/lib.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/state/rules.rs]
depends: [overhaul-p5-ambient-studio-presets]
added: 2026-12-12
---
Repair the split notification system and finish stubbed Ambient widgets.

What & Why:
- Windows Action Center (`notices.rs`) feeds Banners only (never triggers IFTTT rules/rumble), while `/api/notify`, `/notify` OSC, and UI tests trigger Rules only (never lighting Banners/NoticeGlow).
- 6 of 8 `SourceKind::Widget` types (`widget.rs`) are static placeholders (no Countdown math, hardcoded MoonSun, uncached PhotoFrame #1, non-rotating QuoteOfDay, no MessageBoard phone endpoint, fake `WeatherLocal` internet checkbox, no Pomodoro timer transport); gallery thumbnails (`ambient_widgets.rs:176`) render blank without fonts (`font: None`); `SourceKind::Widget` is skipped by `StylePack` & `room_light` (`lumap-sources/src/lib.rs:698-734`); and `PhotoFrame`/`TodoList` read files on main thread every second.

Changes:
1. Bidirectionally bridge `live_input::notices` and `Editor::dispatch_notification` (loop-guarded by source tag) so OS alerts and webhooks both fire Banners/NoticeGlow AND IFTTT Rules/haptics; add clean non-Windows stub notice feedback.
2. Include `SourceKind::Widget(_)` in `is_ambient_widget`, `is_post_widget`, and `set_style_pack()`, and pass `banner::font()` to widget gallery thumbnails.
3. Finish real logic for `Countdown`, solar/lunar `MoonSun`, background-cached multi-image slideshow `PhotoFrame` + file `mtime`-watched `TodoList`, interactive `TimerPomodoro` controls, `/api/widget/message` endpoint for `MessageBoard`, and honest/opt-in `WeatherLocal`, plus `color` picker, Browse dialogs, and OSC params.

Done looks like:
- Tests for OS <-> Rule bidirectional notification routing (no infinite loops), `StylePack` tinting on `Widget` sources, and live rendering of `Countdown`, `MoonSun`, `TimerPomodoro`, and `MessageBoard`.
