---
id: param-menu-more-sliders
title: Put the shared parameter right-click menu on the remaining parameter sliders
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/param_menu.rs]
depends: []
added: 2026-12-14
---
param_menu (Reset, MIDI Learn, Camera Learn, Copy OSC path) is on param_slider, param_toggle, percent_slider, source Speed/Animation speed, the room speed and room tuning. Still without it: the ambient inspectors and widgets (ambient_inspectors.rs, ambient_widgets.rs: Intensity, Hue, Scale and the widget params), notices, now playing, device status, the Perform bus's ambient level row, and source colour parts. Each is one call: param_menu(&r, editor, address, Some(range), fmt) after the slider, plus guarding its change with param_menu::moved(&r) so a right-click does not move the slider. Also teach param_default the defaults of those sources.
