---
id: opt-power-energy-saver-mode
title: Add Power and Energy Saver mode with controller lightbar dimming and runtime eco throttling
status: open
priority: 1
area: app
files: [crates/lumap-sources/src/live_input/device_status.rs, crates/lumap-sources/src/live_input/gamepad.rs, crates/lumap-core/src/haptics.rs, crates/lumap-app/src/settings.rs, crates/lumap-app/src/editor/state/game.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/panels/status_bar.rs]
depends: []
added: 2026-12-10
---
Replace slow WMI Win32_Battery polling with lightweight Windows GetSystemPowerStatus (catching ACLineStatus, BatteryLifePercent, and SystemStatusFlag & 1 Energy Saver) plus GamepadState battery helpers. Add PowerMode (Auto/AlwaysOn/Off) and PowerSettings in Settings to dim the controller lightbar, clear flash, dial back rumble, cap editor preview FPS at 30 Hz, pause heavy background preview renders, and optionally dim ambient mix when Energy Saver, low laptop battery, or low controller battery triggers. Surface clear status pills and controls in Settings, Room Lamp, and the status bar.
