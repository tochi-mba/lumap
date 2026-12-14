---
id: ux-clarity-pin-tooltip-truth
title: Make the Pin a point tooltip say what pins really do
status: open
priority: 3
area: canvas
files: [crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-session/src/square/pins.rs]
depends: []
added: 2026-12-14
---
The Tools menu's Pin a point tooltip (map.rs) says that if the projector moves, lumap uses pins to put the surface back. Nothing in the code does that: a pin is a named point kept in the surface's own 0..1 space (square/pins.rs), drawn on the wall photo, listed in the inspector and answered to scripts through the lab. Either reword the tooltip to match (the Pins empty state in map_actions.rs already says what a pin is), or build the re-alignment it promises. Done when the tooltip and the empty state tell the same true story, with a test on the wording.
