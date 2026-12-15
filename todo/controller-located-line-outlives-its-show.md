---
id: controller-located-line-outlives-its-show
title: The Controller located line goes when the show or the scan it came from goes
status: open
priority: 3
area: ui
files: [crates/lumap-session/src/scan/beacon.rs, crates/lumap-app/src/editor/panels/steps/locate_ui.rs]
depends: []
added: 2026-12-15
---
Seen on the rig: in a show that was never scanned and has no surface 'room-2', the Rig panel said 'Controller located on room-2 (projector-1: 89%, 47%)'. The line came from an earlier show or session. Done: where a controller was found is forgotten when another show is opened or made, and when the surface or projector it names is gone; a test opens a second show and finds no line.
