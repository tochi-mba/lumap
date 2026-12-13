---
id: overhaul-p6-multicontroller-roles-haptics
title: Support multi-controller roles, DualSense HID, DSU demux, and HapticClip waveform studio
status: open
priority: 3
area: game
files: [crates/lumap-sources/src/live_input/gamepad/mod.rs, crates/lumap-core/src/haptics/mod.rs, crates/lumap-app/src/editor/panels/steps/gamepad_ui.rs, crates/lumap-app/src/editor/panels/steps/lamp_ui.rs, crates/lumap-app/src/editor/live_camera.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p5-lamp-lightbridge-simplify]
added: 2026-12-12
---
Upgrade controllers from a single-slot DS4 hack into a true multi-device, multi-role Hardware & Haptics Studio.

What & Why:
- `gamepad.rs` breaks after first XInput slot (`:685`), ignores DSU slot byte `pkt[20]` & MAC `pkt[24..30]` (`:383-511`, causing 2 controllers in DS4Windows to overwrite each other), opens only 1 DS4 HID handle without DualSense PIDs or HID battery (`:625-658`), double-applies a 15% deadzone (`:313` + `state/game.rs:695`), and tears down/recompiles PowerShell C# on step exit (`live_camera.rs:543`).
- Controller UI is split across Game Mode, Room Lamp, Rules, and Settings; haptics only allow fixed 55% square waves (`lamp_ui.rs:249`).

Changes:
1. Replace `GamepadHub` singleton with `Vec<ControllerDevice>` keyed by stable slot/MAC/HID path; demux DSU packets by slot+MAC; add DualSense (`0x0CE6`/`0x0DF2`) + native HID battery + multi-pad XInput; eliminate duplicate 15% deadzone; keep hub alive without PowerShell recompiles (and prepare native Rust HID/XInput backend).
2. Add per-controller **Device Cards** in `Interactive -> Controllers & Haptics` (plus Rig) with explicit role chips (`Player 1..4 | Spatial Room Lamp Prop | Show Remote | Off`), physical `[Identify]` buzz+flash, live deadzone rings & trigger fills, and DS4Windows Passthru / port conflict diagnostics.
3. Upgrade `RumblePulse` to `HapticClip` keyframes (L/R curves, ramps, duty cycle, presets) with live dual-channel waveform visualizer.

Done looks like:
- Tests demuxing 2 simultaneous DSU controller streams without clobbering, DualSense HID packet encode/decode, Role isolation (Player 1 sticks don't drive Room Lamp #2 lightbar), single deadzone behavior, and `HapticClip` evaluator.
