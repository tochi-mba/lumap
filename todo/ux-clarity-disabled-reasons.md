---
id: ux-clarity-disabled-reasons
title: Give every disabled control a reason via on_disabled_hover_text
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map.rs]
depends: []
added: 2026-12-13
---
Add on_disabled_hover_text to: Add cut-out (map.rs:133-141), the Focus map / Unreached shadows / Room features overlays (map.rs:313-324), Show ambient now (ambient.rs:178-185), Clock/Notifications/Widgets toggles (ambient_inspectors.rs), the ambient widget gallery Add buttons (ambient_widgets.rs:251-256), status.rs:46-54, now_playing.rs:36-44, and Include camera scans (dialogs.rs:206-212). Add a UI test that walks the panels and fails on any disabled widget with no hover text, where that can be checked.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
