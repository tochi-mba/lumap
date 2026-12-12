---
id: overhaul-p2-overlays-welcome-onboarding
title: Unify OverlayStack modal discipline, universal scrolling, and 3-path Welcome screen
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/start.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/panels/settings.rs, crates/lumap-app/src/editor/panels/golive.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: [overhaul-p2-five-workspace-shell]
added: 2026-12-12
---
Fix modal shortcut leaks, viewport height clipping hacks, and confusing first-run demo onboarding.

What & Why:
- `shortcuts.rs:99-104` forgets `help`, `scan_sheet`, and `moved_alert` in `modal_open`, letting hotkeys mutate the show behind modals, while `shortcuts.rs:105-118` blocks `Ctrl+K` on Home (`start.rs`).
- `settings.rs:53-63`, `golive.rs:121`, and `scan/mod.rs:91` disable `ScrollArea` at `>= 760px` / `>= 640px`, clipping controls at the app's own default `1280x760` height.
- Fresh first launch (`start.rs:130-135,173-175`) loads `demo_project()` and shows both `"Continue editing Two projector demo"` AND `"Start from the demo"` doing the exact same thing; `"Snow on wall"` (`start.rs:206-212`) gets yanked back to Setup/Show by `go_to_first_open_step` or fails silently with 0 outputs; `New blank show` + `leave_home` misbehaves behind Unsaved Changes; Command Palette (`command_palette.rs`) hides disabled commands silently without explanation.

Changes:
1. Introduce a single `OverlayStack` / `ActiveModal` enum checked in one place by `shortcuts.rs`, enabling `Ctrl+K` everywhere including Home and fixing all modal key leaks.
2. Wrap all modals/settings sheets unconditionally in `ScrollArea::vertical()`, removing all height thresholds.
3. Redesign `start.rs` with 3 crisp paths (`New Empty Room`, `Explore 1/2-Projector Demo`, `Open / Recent / Saved Room Spot`) without duplicating `"Continue demo"` + `"Start demo"`, and fix `Snow on wall` & `New` + `leave_home` ordering (auto-creating output when empty).
4. Add category badges, aligned shortcut keycaps, disabled-reason hints, and Assistant/Lab actions to Command Palette.

Done looks like:
- `startup_tests`, `shortcut_tests` (testing Scan/Help/Home Ctrl+K + blocked underlying keys), and `layout_tests` at `1280x760` with expanded Settings sections pass.
