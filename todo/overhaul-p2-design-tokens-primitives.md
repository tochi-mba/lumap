---
id: overhaul-p2-design-tokens-primitives
title: Build DesignTokens, disciplined semantic palette, mono/SVG icon system, and UI primitives
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/panels/status_bar.rs, crates/lumap-app/src/editor/panels/mod.rs]
depends: [overhaul-p1-stage-arbiter]
added: 2026-12-12
---
Upgrade theme.rs into a studio-grade DesignTokens system (Rerun re_ui + Linear LCH inspired) with clean semantic colors and reusable widgets.

What & Why:
- `SIGNAL` lime (`#D7FF3F`) currently means selection, primary CTA, active sub-tab, active wall mode, hover, unsaved warning (`status_bar.rs:211`), `< 30 fps` (`status_bar.rs:239`), AND `warn_fg_color` (`theme.rs:72`), while `LIVE` coral means both "broadcasting" and "error".
- `status_bar.rs` duplicates pill chrome inline; `controllers.rs:272` uses raw `"v"`/`">"` ASCII triangles; numeric coords/FPS lack tabular monospace figures; vector icons are inconsistent.

Changes:
1. Refactor `theme.rs` into `DesignTokens` separating `SIGNAL` (active focus/selection), `WARNING` amber (`#F0B429` for unsaved, FPS < 30, Hold Wall, `warn_fg_color`), `LIVE` coral (`#FF774D` for on-air/recording), and `DANGER` crimson (`#E5484D` for errors, FPS < 20, panic blackout, lost projector).
2. Add Clippy `disallowed-methods` guardrail forbidding ad-hoc raw `hex_color` outside `theme.rs`.
3. Add bundled tabular monospace font for FPS/px/timecode/OSC values, monochrome crisp tinted SVG icons (`egui_extras` SVG loader), and reusable `ListItem`, `PropertyContent`, `SectionCollapsingHeader`, `InteractivePill`, and `Keycap` primitives.

Done looks like:
- Automated WCAG contrast tests pass for every token pair, clippy raw-color ban passes, and `status_bar`/`controllers` adopt shared primitives cleanly.
