---
id: floating-scroll-bars-eat-clicks
title: Other panels' floating scroll bars take clicks on their rightmost 10 px
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/theme.rs, crates/lumap-app/src/editor/frame.rs]
depends: []
added: 2026-12-14
---
egui's default floating scroll bar is invisible until hovered but senses click and drag over the full 10 px at a scroll area's right edge (egui 0.37 scroll_area.rs, max_bar_rect), above the content laid under it. The Ambient and Interactive left panel now uses ScrollStyle::solid() (frame.rs), which fixed the Ambient piece inspector's Remove, Done and the day strip's last cell. The Design left panel, the inspectors, settings and dialogs still float. Decide whether the theme should set solid (or thin, which allocates 6 px) everywhere; done: no clickable control can sit under a scroll bar's sense area, and the doc screenshots are rerun.
