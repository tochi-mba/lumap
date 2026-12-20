---
id: relief-misreads-said-and-in-layers
title: The scan results say how many readings could not be right, and Grey by depth is in the layers menu
status: open
priority: 3
area: scan
files: [crates/lumap-app/src/editor/panels/scan/done.rs]
depends: []
added: 2026-12-20
---
Left from depth-for-every-reading. ReliefMap::misread (one flag per camera pixel, lumap-session ScanData::relief) is counted nowhere a person sees: add a line to the results' facts such as '2 % of readings looked wrong (shiny or bounced light)'. The Grey by depth switch is only in the toggle row; add it to done_menu's right-click layers and update that menu's label-order test.

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.
