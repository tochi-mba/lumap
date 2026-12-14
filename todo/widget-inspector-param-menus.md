---
id: widget-inspector-param-menus
title: Put the parameter menu on the widget inspector's sliders
status: open
priority: 3
area: controls
files: [crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs]
depends: []
added: 2026-12-14
---
The parameter menu (Reset, Copy OSC path, Learn MIDI) was added to the widget inspector's sliders while that inspector was being moved to ambient_widget_inspector.rs by another change; the merge kept the moved inspector, without the menus. Add them again there with param_menu (see how ambient_inspectors.rs and pet_illusion_ui.rs do it), including the new brightness cap slider.
