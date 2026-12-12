---
id: overhaul-p0-projector-dpi-focus
title: Fix projector mixed-DPI bounce, window recreation, disconnect traps, and focus theft
status: open
priority: 1
area: output
files: [crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/panels/steps/setup_checks.rs]
depends: []
added: 2026-12-12
---
Fix the root causes of projectors showing desktop wallpaper, wrong monitors, trapped single-screen UI, and stolen focus.

What & Why:
- `outputs.rs:131-136,359-360` (`initial_pos_for_root_scale`) divides projector physical coords by laptop `root_ppp`, then `egui-winit` multiplies by projector scale `1.0`, yanking projector windows back onto 150-250% DPI laptops.
- Toggling `.with_active(false)` on Game Mode or `.with_taskbar` (`outputs.rs:358,367-369`) causes `egui` `ViewportBuilder::patch` to destroy & recreate the OS window while `self.wall` (`OutputUiState`) retains stale `fullscreen: true`, preventing `SetMonitor` from running.
- `displays.rs:170-227` sets `rescan_displays = true` yet reads 2s-stale `self.monitors` immediately; `setup.rs:33,235` disagrees with `placed_on_index` on renumbered displays; Linux connector prefixes (`eDP-1`/`HDMI-A-1`/`DP-1`) collide into `"Display 1"` (`setup.rs:14-30`).
- Mid-show projector unplug (`displays.rs:261-269`) drops `self.wall` and turns the output into an unclosable `AlwaysOnTop` window dumped onto the laptop screen; `setup.rs:497-504` compares `window_positions` in egui points against physical pixels; `Wall checks -> Test pattern` (`setup_checks.rs:37-65`) uses `scan_pattern`, blacking out other projectors; `winit`'s `set_fullscreen` steals OS focus from `ViewportId::ROOT`, breaking `Space`/`Esc`/`Game` keys.

Changes:
1. Introduce per-output window FSM (`Closed | Floating | Warming | Fullscreen | WaitingForMonitor`) with immutable `.with_active(false)`, separate floating vs fullscreen `ViewportId`s, synchronous monitor refresh before open/scan, physical-px placement without per-frame root-DPI deltas, Wayland `with_monitor`, and macOS switch handling.
2. On projector disconnect, transition to `WaitingForMonitor`, close/hide the OS window so it never covers the laptop, surface a calm reconnect pill, and auto-reattach on reconnect.
3. Add a single-screen fullscreen warning + `Ctrl+Shift+D` emergency kill-switch; unify `MonitorInfo` (`placed_on_index`, connector names, `is_editor` flag) and store physical pixels for `"Use current window position"`.
4. Restore focus to `ViewportId::ROOT` after `SetMonitor` and mirror critical keyboard/game inputs inside `show_output_windows`; move `Wall checks -> Test pattern` variants into `output.overlay`.

Done looks like:
- Unit/integration tests for `WindowSpec` mixed-DPI math, `ViewportId` stability, monitor hot-unplug hiding & reattach, `placed_on_index` parity, and cross-viewport shortcut forwarding.
