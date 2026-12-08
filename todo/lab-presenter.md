---
id: lab-presenter
title: The lab goes where it works: navigate, scroll into view, ring the control
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/lab/plugin.rs]
depends: []
added: 2026-12-08
---
Plan docs/plans/lab-ui-parity.md PR 4: the presenter sets the step and selection, sends AccessKit ScrollIntoView, and puts a SIGNAL ring round the control for about 700 ms; place_for_address for params. Never in show mode. Done: kittest that every lab action lands on its step and control.
