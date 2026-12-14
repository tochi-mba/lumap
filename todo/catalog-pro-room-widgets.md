---
id: catalog-pro-room-widgets
title: Add 7 pro OLED-black wall widgets (AudioScope, HabitGrid, DayAgenda, SystemHud, StatusTiles, BreathPacer, KineticType)
status: open
priority: 2
area: ambient
files: [crates/lumap-core/src/project/widget.rs, crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/source_set.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs]
depends: [overhaul-p5-unified-notices-widgets]
added: 2026-12-13
---
Add 7 local-first, glanceable, OLED-black wall widgets turning walls into bespoke living-room, wellness, music, and studio displays without touching external cloud services.

What & Why:
- Beyond `TimerPomodoro`, `Countdown`, `MoonSun`, `PhotoFrame`, `QuoteOfDay`, `TodoList`, `MessageBoard`, and `WeatherLocal`, rooms and studios shine with high-craft music visualizers (`AudioScope`), `.lrc` synced wall lyrics (`KineticType`), streak calendars (`HabitGrid`), `.ics` day timelines (`DayAgenda`), breathing meditation visuals (`BreathPacer`), PC telemetry (`SystemHud`), and local Home Assistant/webhook badges (`StatusTiles`).

Changes:
1. Extend `WidgetKind` (`project/widget.rs`, `ALL: [Self; 15]`) + backward-compatible `WidgetConfig::mode` & `WidgetConfig::peak` + params `["mode"]`, `["peak"]`, `["path"]`, `["color"]`, `["tile", idx]`, `["checkin"]`:
   - `AudioScope` (`vinyl` rotating platter + album label + tonearm | `radial` 36-spoke spectrum | `oscilloscope` Lissajous ribbon | `vu` ballistic meters).
   - `HabitGrid` (12-week OLED dot/square streak calendar + `POST /api/widget/habit` & `/source/<id>/checkin`).
   - `DayAgenda` (24h timeline parsed from local `.ics` or inline `HH:MM-HH:MM Title` + `"NEXT UP"` + glowing `"now"` needle).
   - `SystemHud` (4 concentric arc gauges + 30-sample sparklines for CPU, RAM, GPU/FPS, Disk/Thermal via platform-isolated `crates/lumap-sources/src/live_input/telemetry.rs` + `FakeTelemetry`).
   - `StatusTiles` (2x3 / 3x2 local Home Assistant/MQTT/OSC badge grid via `POST /api/widget/tile` or `/source/<id>/tile/<idx>`).
   - `BreathPacer` (`box` 4-4-4-4 | `478` | `coherent` 5.5-5.5 pure-black expanding petal sculpture exporting `(phase, stage)` for optional DS4 lightbar/rumble sync).
   - `KineticType` (live `.lrc` time-synced lyrics matching `NowPlaying` track or timed wall typography).
2. Split `lumap-sources/src/widget.rs` cleanly into `crates/lumap-sources/src/widget/` submodules (`mod.rs`, `media.rs`, `productivity.rs`, `telemetry.rs`, `wellness.rs`) keeping every file `< 500` lines, with zero grey boxes and dynamic 1-24 FPS ticking + `StylePack`/`RoomLight` integration.

Done looks like:
- Tests verify all 15 `WidgetKind::ALL` variants render pure-black outer margins & respect `peak` cap, `.ics` agenda parser, `.lrc` lyric interpolator, `HabitGrid` streaks, `BreathPacer` cycles, `FakeTelemetry` HUD, `POST /api/widget/{tile,habit}` routes, and `cargo xtask check-platforms-isolation`.
