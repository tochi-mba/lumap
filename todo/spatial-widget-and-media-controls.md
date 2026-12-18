---
id: spatial-widget-and-media-controls
title: Modality-adaptive controls for every widget, media playback item, and wall target
status: open
priority: 1
area: core
files: [crates/lumap-core/src, crates/lumap-core/src/spatial_menu_engine.rs, crates/lumap-sources/src/spatial_menu.rs, crates/lumap-session/src/state/spatial_menu.rs, crates/lumap-session/src/state/spatial_menu_runtime.rs, crates/lumap-control/src/web/routes.rs, crates/lumap-control/src/web/types.rs, crates/lumap-control/assets, tests/remote]
depends: [phone-wall-inventory-and-item-menu]
added: 2026-12-18
---
When you open a contextual menu on a piece playing a video or Now Playing track, you should immediately get Play/Pause, Seek, Skip, and Volume -- not just generic Move/Hide buttons. Every widget and media type needs tailored, sensible controls mapped cleanly across Phone Remote, Controller Radial Menu, Gyro Pointer, and Hand Big-Button Wall Menu, with live surface-anchored audio that follows the widget when moved across walls.

**What to build & every edge case to handle:**

1. **Unified `WidgetControlDeck` capability model (`crates/lumap-core/src/widget_controls.rs`):**
   - Declarative semantic mapping from each piece/widget/source kind to typed actions (`TogglePlayPause`, `SeekRelative(secs)`, `PrevTrackOrSlide`, `NextTrackOrSlide`, `VolumeDelta(delta)`, `SetVolume(val)`, `ToggleMute`, `TimerStartPause`, `TimerAddMinutes(5)`, `TimerReset`, `ChimeMuteToggle`, `ChimeTestOnWall`, `CyclePreset`, `ReloadContent`, `ScrollStep(dir)` plus universal `MoveToWall`, `PinToggle`, `ShowHide`, `Remove`):
     - **`Video` / `NowPlaying`:** Play/Pause (primary), Mute toggle, Volume -/+, Seek/Skip Prev & Next, Loop toggle.
     - **`Clock`:** Chime Mute, Cycle Audio Preset, Test Chime on Wall, 12h/24h toggle.
     - **`Timer` / `Pomodoro`:** Start/Pause (primary), +5 min, Reset, Chime Mute.
     - **`PhotoFrame` / Slideshow:** Prev/Next Photo, Pause/Resume slideshow, Interval/Fit mode.
     - **`MessageBoard`:** Quick edit text, Clear board, Pin toggle.
     - **`WeatherCalendar` / Live feeds:** Refresh data, Compact vs Detailed view.
     - **`WebLink` / Browser card:** Open/Reload link, Scroll Up/Down, Zoom +/-.
     - **`MemoryPin` / `WallButton` / `Companion`:** Preserve existing specialized actions cleanly inside the same capability registry.

2. **Sensible mapping per input modality (never cramped):**
   - **Phone Remote (`remote-wall.js` bottom sheet):** Full deck -- large Play/Pause hero button, transport skip/seek row, smooth volume slider (throttled `<= 60 ms`), quick preset chips, and expandable Position/Surface Arrange drawer.
   - **Controller Radial Menu:** Caps primary ring at **5-6 spacious slices** + hardware shortcuts (`Cross`/`A` triggers primary action e.g. Play/Pause, `L1`/`R1` triggers Prev/Next or Volume -/+, `R-stick`/DPad navigates, `Circle`/`B` closes) plus a dedicated **`Arrange...`** sub-ring (`Grab & Move`, `Next Wall`, `Pin`, `Hide`).
   - **Gyro Pointer & Hand Big-Button Wall Menu:** Renders item-specific icon + short verb tiles (`Play`, `Pause`, `Mute`, `+5m`, `Next`, `Arrange`) at high-contrast dark-room scale (`>= 12%` tile width for hand dwell rings) with immediate visual state reflection (`Play` flips to `Pause` live).

3. **Customizable per-widget control preferences (zero `SCHEMA_VERSION` bump):**
   - Users can customize which actions appear on the primary ring vs the `Arrange...` sub-ring per widget kind (`WidgetControlPrefs` in `Project::extra` / `ambient-room.toml` with `#[serde(default)]`) so favorite shortcuts sit right at the top.

4. **Wall Transport HUD & Live Spatial Audio Follow:**
   - Executing a media or widget action displays a calm, translucent **1.5 s on-wall status pill/HUD** on that specific surface (e.g. `|| Paused` or `Vol 72%`, scaled safely under Evening Wind-Down and softened under Focus mode).
   - Adjusting volume/mute or moving a playing Video / Now Playing source to another wall updates live gain and glides its `room_audio::Place` pan smoothly across the room's speakers without restarting playback.
   - Verify capability mapping, modality ring size caps, live transport round-trips, spatial audio pan follow on move, and Phone/Desktop UI tests.
