---
id: library-room-widget-tiles
title: Seven room widgets cannot be added from Design's Library
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/content_widgets.rs, crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs]
depends: []
added: 2026-12-14
---
Design's Library 'Live widgets' section (content_widgets.rs) offers only 8 of the 15 WidgetKinds; Audio scope, Habit grid, Day agenda, System HUD, Status tiles, Breath pacer and Kinetic lyrics are reachable only from the Ambient workspace's 'Widget gallery' (ambient_widgets.rs) or by changing 'Widget kind' on an existing widget. Someone mapping a show in Design never sees them. Do: add a tile per missing WidgetKind (built from WidgetKind::ALL so a new kind appears by itself), with the same right-click menu as the other tiles. Done: a UI test finds a tile for every WidgetKind label in the Library, and the 'tiles pinned at 16' test is updated.
