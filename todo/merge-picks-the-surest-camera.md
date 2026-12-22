---
id: merge-picks-the-surest-camera
title: Several cameras: the surest reading wins, not the brightest
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/merge.rs, crates/lumap-vision/src/walkaround.rs, crates/lumap-session/src/scan/multicam.rs, crates/lumap-session/src/scan/walkaround_store.rs, crates/lumap-vision/src/pixel_rule_tests.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

`merge_projector_views` (merge.rs) picks the camera for each projector pixel by contrast over band and calls it unsure when two views differ by over 2 px, however well each was read. An extra camera's error picture is thrown away: `AuxScanView` (scan/multicam.rs) and `WalkaroundSpot` (walkaround.rs) keep the map only.

What: `CameraViewInput` gets an optional error picture; among clean views the one with the smallest error wins (contrast over band where a view has none, as today); two views disagree when they differ by over 2 px and over 3 times their errors together. `AuxScanView` and `WalkaroundSpot` keep, save and load their error picture beside their map (optional file, no format bump).

Done looks like: a made pair of cameras, one bright and badly read in a patch and one dim and well read, where the chosen readings lie measurably nearer the truth than today's choice (state both); two poor views 3 px apart are not called bounced light, two good ones are; a view saved without the file merges as today; one test goes through `merge_views`. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
