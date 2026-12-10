---
id: ui-show-mode-operator-deck
title: Upgrade Show Mode screen into a touch-friendly live operator deck with scroll and unlock banner
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: []
added: 2026-12-10
---
Upgrade the nearly read-only Show Mode screen into a scrollable, booth-legible live operator deck with a large GO button plus next-cue preview, Blackout toggle, Master level slider, Record toggle, ambient sound controls, collapsible Phone Remote URL/QR block, and a prominent Press Escape again to unlock countdown banner on the first Escape press (plus an explicit unlock control for touchscreens). Done when live shows can be operated cleanly by mouse, touch, or keyboard without leaving Show Mode.
