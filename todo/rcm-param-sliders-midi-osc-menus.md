---
id: rcm-param-sliders-midi-osc-menus
title: Add universal parameter slider/toggle & top-bar live-pill right-click menus (Reset, MIDI Learn, Camera Learn, Copy OSC)
status: open
priority: 2
area: controls
files: [crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/source_settings.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs]
depends: []
added: 2026-12-13
---
Attach a universal right-click context menu helper (`param_context_menu`) to every automated parameter slider, toggle, Master fader, and top-bar status pill.

What & Why:
- TouchDesigner, Resolume, and OBS all let operators right-click any parameter to reset it to default, arm MIDI/Camera Learn, or copy its OSC address in one click. Currently `param_slider` / `param_toggle` require separate tiny Learn buttons and offer no quick Copy OSC or Reset-to-default action.

Changes:
1. Build a shared `param_context_menu(ui, editor, address, default_value)` helper in `panels/mod.rs` and attach it inside `param_slider`, `param_toggle`, and custom source/inspector sliders (`Opacity`, `Level`, `Speed`, `Hue`, `Scale`, `Feather`, `Master`):
   - `Reset to default (<val>)` (one undo step via `editor.edit`).
   - `MIDI Learn` / `Clear MIDI binding (<n> bound)`.
   - `Camera Learn (zone / gesture)` / `Clear Camera binding`.
   - `Copy OSC path` (copies `/lumap/...` via `ctx.copy_text(...)` and shows status confirmation).
2. Top-bar control RCM (`shell.rs`):
   - Right-click `Master` fader: `Reset to 100%`, `Fade to 0% (Black)`, `MIDI Learn Master`.
   - Right-click `Projector on`: `Open all placed windows`, `Identify all`, `Stage Layout`.
   - Right-click `Blackout`: `Fade out / Toggle`, `Hold Wall Snapshot`.

Done looks like:
- `param_slider` / `param_toggle` and top-bar controls all expose clean right-click menus tested with `egui_kittest` (resetting value in 1 undo step, arming MIDI/Camera learn, copying OSC path).
