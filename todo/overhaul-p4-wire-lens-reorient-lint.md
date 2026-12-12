---
id: overhaul-p4-wire-lens-reorient-lint
title: Wire merge_projector_views, LensDistortion undistort, wall_lint preflight, and reorient/text_bands
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/homography.rs, crates/lumap-vision/src/wall_lint.rs, crates/lumap-app/src/editor/scan/data.rs, crates/lumap-app/src/editor/scan/reorient.rs, crates/lumap-app/src/editor/state/readiness.rs]
depends: [overhaul-p4-actioncam-multicam-sync]
added: 2026-12-12
---
Connect existing vision quality, multi-view merge, lens undistortion, and linting algorithms into everyday app paths.

What & Why:
- `scan/multicam.rs:329` (`merge_views` -> `merge_projector_views`) has 0 callers in `ScanData`.
- `LensInfo::to_lens()` & `homography::fit_undistorted()` have 0 production callers despite fitting distortion on every scan (`scan/data.rs:270`), leaving wide-angle distortion in wall/square/align fits.
- `wall_lint::check_wall_frame` runs only on HTTP `/lab/lint`, never in Go-Live Preflight or Map; `reorient_scan` fails on cropped letterboxes (`old.crop == new_view.crop`) and skips `scan.views`; `text_bands` only appears in Ambient, not Step 3 Content clocks/notices.

Changes:
1. Build and cache `MergedProjectorMap` in `ScanData::derive`/`load` whenever `!scan.views.is_empty()`, using merged coverage for photo/unreached/troubles and flagging cross-camera `unsure` bounce regions for closer passes.
2. Pass `scan.stats.lens.map(LensInfo::to_lens)` through `homography::fit_undistorted` into wall plane fit, surface squaring, alignment check, and drift check.
3. Run `wall_lint::check_wall_frame` inside Go-Live preflight & Map inspector health warnings; support crop-offset remapping and `scan.views` in `reorient_scan`; surface `text_bands` suggestions for regular Clock/Notifications/Widget placement.

Done looks like:
- Tests verifying `ScanData` computes `MergedProjectorMap` rescues on glare spots, lens-undistorted square/align error reduction on barrel-distorted synthetic scans, and `wall_lint` warnings appearing in Go-Live readiness.
