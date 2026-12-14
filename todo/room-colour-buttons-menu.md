---
id: room-colour-buttons-menu
title: Colour menu on the room effect, paint and room edges colour buttons
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/steps/room.rs, crates/lumap-app/src/editor/panels/steps/roomview.rs, crates/lumap-app/src/editor/panels/param_menu/colour.rs]
depends: []
added: 2026-12-14
---
Every source colour now has live addresses /source/<id>/color/r|g|b|a (lumap-core project/colour_params.rs, Room, Paint and RoomEdges included) and the shared colour right-click menu (param_menu::colour_menu: Reset colour as one undo step, Copy colour's OSC paths) is on the banner, glow, clock, pet, illusion, widget, status, now-playing, generator Tint and solid Colour buttons. Three colour buttons still have no menu: the room effect's Tint and paint's Colour in panels/steps/room.rs (labels "Tint" and "Colour") and the room edges' "Line colour" in panels/steps/roomview.rs. Call colour_menu(&response, editor, id) after each button's own edit. Done: right-clicking each offers both items, Reset colour puts a room effect back to white in one undo step (a UI test in ui_tests/room_fx_tests.rs).
