---
id: ux-clarity-surface-inspector
title: Simplify the Surface inspector: Opacity vs Level, duplicate alignment checks, Crop, Masks and Pins
status: open
priority: 2
area: canvas
files: [crates/lumap-app/src/editor/panels/steps/map_inspector.rs]
depends: []
added: 2026-12-13
---
Show Opacity and Level as percentages with tooltips (Level = brightness trim set by Balance levels). Merge "Check the outline" and "Check this surface's alignment" into one Check alignment action. Group Snap to edges / Make level / Square to the object into one Fit to scan menu. Put the curve grid stepper next to Make it curved. Label the Precise rows by corner and X/Y. Crop: % readout, darkened outside area, a Reset button. Masks: a Cut-out / Window segmented control instead of the checkbox, feather shown as a percentage, a tip to double-click an edge to add a point, and an empty state for Pins (map_actions.rs:18-20). Trim the floating action bar to about 5 buttons.

Source: UI/UX clarity audit 2026-12-13 (Walkaround screenshot + Map/Canvas/Content subagent report).
