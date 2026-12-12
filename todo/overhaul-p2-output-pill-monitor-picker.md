---
id: overhaul-p2-output-pill-monitor-picker
title: Add top-bar Output Status Pill, Hold Wall toggle, and interactive Visual Monitor Picker
status: open
priority: 2
area: output
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/stage.rs, crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/outputs.rs]
depends: [overhaul-p2-five-workspace-shell, overhaul-p0-projector-dpi-focus]
added: 2026-12-12
---
Make Preview-vs-Live output routing, wall ownership, and multi-monitor setup unmistakable.

What & Why:
- `"Projector on"` glows green even for hidden 480x270 floating windows; there is no private-edit `Hold Wall` freeze; Stage view monitor rectangles (`stage.rs:100`) are non-interactive, omit `(Editor)`/`Live` badges, use raw OS names, and lie about `(x, y)` dragging vs fullscreen placement; `"Suggest blends"` fails when extended OS monitors don't overlap; `[`/`]` gamma match adjusts `canvas.output` rather than selected output; white balance ignores `scan.black`, `framing.footprint`, and linear light.

Changes:
1. Replace `"Show on wall"` with an unmistakable Output Status Pill (`Output: Off`, `LIVE: Disp 2`, `PREVIEW WINDOW`, `DISCONNECTED`, `HOLDING WALL`, `BLACKOUT`) + Wall Owner badge, opening a rich Monitor Picker popover (`Identify (1,2,3)`, `Test Card`, `Hold Wall`, `Push to Wall (Fade)`).
2. Upgrade `stage.rs` into an interactive rig map: clickable monitors to assign projectors, live mini-previews, `(Editor)` & DPI badges, optical edge-blend overlap preview decoupled from OS desktop geometry.
3. Collapse 7 calibration sliders into clean expandable `"Colour & white balance"`, fix `measure_white_balance_gain` (subtract `scan.black`, mask by `footprint`, compute in linear space), show live edge-blend curve preview, and target `Selection::Output` first for `[`/`]`.

Done looks like:
- kittests for Output Pill states, `Hold Wall` snapshot freeze, click-to-assign on Stage view, and white-balance unit tests checking ambient subtraction & footprint masking.
