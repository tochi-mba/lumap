---
id: wall-sim-mini-window-ux
title: Build Simulated Wall Mini-Window UX (Floating PiP, Detached OS Window, Offline Room Breaker/Show Mode & Split Wipe)
status: open
priority: 1
area: ui
files: [crates/lumap-session/src/settings.rs, crates/lumap-session/src/room.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-app/src/editor/panels/output_pill.rs, crates/lumap-app/src/editor/panels/show_mode.rs, crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-app/src/editor/panels/widgets.rs]
depends: [wall-sim-gpu-compositor]
added: 2026-12-13
---
Deliver a complete, discoverable Simulated Wall Mini-Window (`crates/lumap-app/src/editor/wall_sim.rs` + `wall_sim_paint.rs`) so users can design, rehearse Show Mode, play Room Breaker, and test Room FX on their room scan with zero hardware connected.

What & Why:
- Users opening a scanned show away from their projector have no way to see what their show looks like on the scanned wall, test Room Breaker/Show Mode/Hold Wall/Snow, or compare dark midnight vs daylight room lighting without plugging in a physical display.

Changes:
1. Persistence & State (`settings.rs`, `editor/mod.rs`):
   - Persist `WallSimSettings` (`host: EmbeddedPip | DetachedViewport`, `always_on_top`, `aspect_locked`, `mode`, `room_ambient`, `ambient_source`, `optics_sim`, `show_controller_glow`, `show_handles`, `follow_hold_wall`, `detached_pos`, `detached_size`, `pip_rect`).
   - Add runtime `WallSimState` (`open`, `collapsed`, `view: FollowCanvas | AllProjectors(SeenFrom) | SingleProjector(String)`, `split_x`, `split_vertical`, `dragging_split`, `zoom`, `pan`, `sim_touch_mode: Off | ShadowBlob | LightSpot | HandPinch`, `sim_pointer`, `prompt_dismissed_for`).
2. Dual-Mode Host (`wall_sim.rs`, `frame.rs`):
   - **Embedded PiP**: Floating `egui::Area` clamped cleanly between top bar and status bar, auto-hiding 26px header with drag move + canvas corner snap, collapse `--`, Pop Out `^`, Close `x`, aspect-locked bottom-right resize handle (`240x150` min..85% max).
   - **Detached OS Viewport**: `ctx.show_viewport_immediate` (`lumap -- Simulated Wall`, decorated, resizable, optional `AlwaysOnTop`, never fullscreen/`SetMonitor`, headless fallback `egui::Window` for `egui_kittest`). Closing it clears `wall_sim.open` without affecting `open_outputs`.
3. Compact Control Strip & Features:
   - Mode pills (`Wall Sim` | `Raw` | `Wipe`), `Dark-Light` Room Darkness/Daylight slider + `"Scan"` reset chip, Viewpoint switcher (`All Projectors`, `Audience`, `Proj: ...`, `Follow Canvas`), `Optics` & `DS4 Glow` toggles, zoom/pan, draggable Split-Wipe line.
   - Offline controller glow: evaluate `resolve_lightbar_target` even when `live.gamepad.is_none()`, render DS4 marker/halo, and support RCM `"Pin virtual controller here"` (sets `controller_location` via `scan.corr`/`map`).
   - Offline testing: support `Hold Wall` (`HELD` badge + `output_scene`), Show Mode rehearsal (`draw_countdown`, `draw_wall_toast`, `paint_reveal` + button on `show_mode.rs`), auto-open on offline `quick_play_game` with pointer/keyboard steering, and `sim_touch_mode` pointer injection into `room::Runtime` (`room.rs`) to test `ShadowFill`/`Snow`/`Bounce`/`Paint` offline.
4. Seamless Discovery:
   - Auto-prompt pill when `!wall_sim.open && !scans.ready().is_empty()` and projectors are unplugged (`"Projector unplugged -- Open Wall Sim Mini-Window"`), Top Bar `"Wall Sim"` toggle next to `output_pill`, `output_pill` button, `Ctrl+Shift+M` everywhere (`shortcuts.rs` + `widgets.rs`), 5 Command Palette entries, and full right-click context menu.

Done looks like:
- `egui_kittest` tests verify opening/closing via Top Bar & `Ctrl+Shift+M`, Embedded PiP <-> Detached Viewport toggle preservation, mode switching (`SimulatedWall`/`RawProjector`/`SplitWipeCompare`), Darkness/Daylight slider updates, unplugged-projector auto-prompt pill, offline `Room Breaker` auto-launch + pointer steering, and right-click context menu actions.
