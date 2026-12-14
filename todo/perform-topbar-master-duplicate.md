---
id: perform-topbar-master-duplicate
title: Perform shows two Master sliders on a wide window
status: open
priority: 3
area: show
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/steps/bus.rs]
depends: []
added: 2026-12-14
---
From 1520 px of width the top bar draws its own Master slider and ambient sound toggle (shell.rs, top_controls_items). On Perform the safety bus right under it has Master too, so a wide window shows the same fader twice, and a UI test that looks for the one control named Master finds two. Wanted: on Perform (and in LIVE LOCK) the top bar leaves its Master out, or the top bar's goes for good now that the bus has it. Done looks like: a ui_test at 1600 px wide on Perform that finds exactly one slider named Master.
