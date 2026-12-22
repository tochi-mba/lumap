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

## Checked against the bar (2026-12-22)

Where it lives (seen by grep, 2026-12-22): the switch's word is `GREY_BY_DEPTH` = "Grey by
depth" in `crates/lumap-app/src/editor/panels/scan/relief_view.rs` (10), tested by
`ui_tests/grey_depth_tests.rs`; the result is `panels/scan/done.rs` and its right-click menu
`panels/scan/done_menu.rs`; the readings are `ScanData::relief` in
`crates/lumap-session/src/scan/data.rs` (540: `(k, error, misread)`). The menu's label-order
test was not found by grep for `label_order`: look in `ui_tests/context_menu_tests.rs`.

UI/UX:
- The new fact, among the result's facts, in plain words: "2 % of the readings looked wrong
  (shiny things or bounced light). lumap left them out." Shown only when it is over a share
  worth saying (pick it, for example 1 %); at 0 nothing is added. Over a larger share (for
  example 10 %) it adds the next step: "Covering shiny things or dimming the room and scanning
  again usually helps."
- For an expert the exact count is on hover.
- "Grey by depth" in the right-click layers menu has the same words as the toggle, shows a
  tick when on, and both stay in step. Its accessible name is the same in both places.
- Never shown during a live show.
- Guide: `docs/rig/scan-details.md`; CHANGELOG line.

Done looks like: a UI test that opens the result of a fake scan with misreads and reads the
line; one that turns "Grey by depth" on from the right-click menu and sees the toggle row
agree; the menu's order test updated.

Size: one change.

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.
