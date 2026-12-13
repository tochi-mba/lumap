---
id: ux-clarity-projector-inspector
title: Projector inspector: label the blend graph, merge the two test-pattern pickers, fix Reset colour
status: open
priority: 2
area: setup
files: [crates/lumap-app/src/editor/panels/steps/setup.rs]
depends: []
added: 2026-12-13
---
Add a legend and plain caption to blend_curve_preview (setup.rs:498-555). Collapse Edge blending and hide Suggest blends when there is only one projector. Merge the Calibration overlay with the Test pattern menu (setup_checks.rs). Fix the Gamma match tooltip to Alt+[ / Alt+]. Rename Reset colour to Reset white balance, or make it reset every colour field. Reword the glare results in plain English.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
