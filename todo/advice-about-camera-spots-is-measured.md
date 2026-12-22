---
id: advice-about-camera-spots-is-measured
title: Good spot, step to the left and one look was enough are only said when lumap measured it
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/walkaround.rs,crates/lumap-app/src/editor/panels/scan/walkaround_ui.rs,crates/lumap-app/src/editor/panels/scan/next_look_decide.rs,crates/lumap-app/src/editor/panels/scan/next_look_ui.rs]
depends: []
added: 2026-12-22
---
Found by the scan audits of 2026-12-22. Good spot looks only at whether the picture differs from the last one, so a camera at the ceiling is praised; check_spot_before_scan exists and is not used. The next angle comes from a fixed list and is written down as the angle the photo was taken from. One look was enough is also said when corners are in doubt but no photo would help.

## Docs & ADRs to update
docs/rig/scan.md
