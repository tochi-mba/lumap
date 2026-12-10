---
id: ui-chrome-bars-and-feedback
title: De-crowd top bar, coach bar, status bar, and unify error vs status toast channels
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/shell.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/theme.rs]
depends: []
added: 2026-12-10
---
Move the step_tab checkmark inside the tab pill so switching steps stops shifting tab widths, tighten top_controls so 1280px laptops stay on one clean top bar row, and make the Coach bar dismissible/collapsible with safe wrapping. Remove the redundant permanent Check updates button from the status bar (keep the banner when an update exists) and make snap, zoom %, OSC, and unsaved clickable quick-actions. Deduplicate state.error display (remove the duplicate at the bottom of surface_panel), move error toasts off the canvas toolbar overlap, and introduce typed error toasts distinct from neutral 4s status messages for failed Map/Scan actions. Done when global chrome fits cleanly at 1280x720 with interactive status indicators and unambiguous feedback.
