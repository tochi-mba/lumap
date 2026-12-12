---
id: overhaul-p2-five-workspace-shell
title: Replace 4-step wizard with 5-workspace shell, Starter/Studio toggle, and Info/Status footer
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/frame.rs, crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/assistant.rs, crates/lumap-app/src/editor/panels/status_bar.rs]
depends: [overhaul-p2-design-tokens-primitives, overhaul-p1-command-bus]
added: 2026-12-12
---
Replace the forced 4-step wizard and cramped wrapping toolbars with an invariant 5-workspace studio frame.

What & Why:
- `shell.rs:95-457` packs 14+ labeled controls causing 2-row wrapping at 1280x760; `coach` + `map toolbar` + `active_wall_mode_bar` + `status_bar` crush canvas height; 3 sidebars (Left + Right + docked Assistant) crush canvas width to ~300px; `arrange_for_step` destroys `WholeRoom` on step switches; `Readiness` yanks users away from chosen views (`go_to_first_open_step`).

Changes:
1. Replace `Step::{Setup, Map, Content, Show}` with 5 peer Workspaces: `Rig | Design | Ambient | Interactive | Perform` in a fixed 40px single-row top bar.
2. Add additive `Starter | Studio` disclosure toggle (never moving Starter controls; reveals low-frequency Studio sections cleanly + inline `Advanced >` links).
3. Move AI Assistant (renamed `Lumap Co-Pilot`) out of its 3rd sidebar column into a toggleable slide-over drawer or tabbed right-rail panel so at most 2 rails flank the canvas; stop canvas entity selection from hijacking Ambient/Interactive/Perform tabs.
4. Upgrade bottom `status_bar.rs` with Ableton-style hover `Info View` (left) + Blender-style `Dynamic Keymap Hint Bar` (right) + compact telemetry pills.

Done looks like:
- `layout_tests` pass at 800x500, 1280x760, and 4K with zero top-bar wrapping, zero 3-sidebar crush, and clean workspace navigation via mouse & `Ctrl+1..5`.
