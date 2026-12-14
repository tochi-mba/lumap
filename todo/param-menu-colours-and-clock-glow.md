---
id: param-menu-colours-and-clock-glow
title: Parameter menu on colour buttons, and an address for a clock's glow
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/param_menu.rs, crates/lumap-core/src/project/params.rs]
depends: []
added: 2026-12-14
---
The shared parameter right-click menu (param_menu.rs) is on every parameter slider now except two kinds. Colour buttons (a generator's or solid's colour, the banner, glow, pet, illusion, widget, status and now-playing colours) edit four parts (/source/<id>/color/r..a where they have addresses, none for most) from one button, so one address does not fit: decide what their menu offers (Reset colour as one undo step over all four parts, Copy the colour's OSC paths) and give the panels' colours addresses. A clock's Clock glow slider has no parameter address at all (SourceKind::Clock is not in get_param/apply_patch): add /source/<id>/glow, then param_menu on it. Done: the menu on those controls and a UI test that resets one.
