---
id: local-maps-weigh-by-each-readings-error
title: Depth steps and outlines read the map by each reading's own error
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/outline.rs, crates/lumap-vision/src/depth.rs, crates/lumap-vision/src/stereo_pose.rs, crates/lumap-vision/src/doubt.rs]
depends: [wall-fit-gets-the-scans-own-errors]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

`local_map_inner` in outline.rs fits a small tilted plane through the readings round a point, weighed by `band_weight`; depth.rs, stereo_pose.rs and testroom.rs read the map through it. doubt.rs calls a pixel coarse by its band alone (`COARSE_BAND`), so a clean stripe edge counts as doubtful though it is read best.

What: `local_map` and `local_map_precleaned` take the error picture; the doubt chooser asks the reading's sigma and chance of being wrong where they are known. The two fits (across and down) are separate, so each takes its own axis's weight.

How to weigh: `reading_error::trust_at` gives a `homography::PairTrust` (a weight and a limit an axis) from the scan's error picture and falls back to the band, exactly as before, where a scan has none. An old scan must come out bit for bit as it does today, with a test like `a_scan_without_errors_gives_the_very_same_wall` in `reading_trust_tests.rs`.

Done looks like: on made readings with a few known bad ones that say so, the local map's place is measurably nearer the truth than by bands (state both), and a clean stripe edge is no longer chosen as a doubtful place while a dark one is. UI/UX: the unsure places offered for a close-up move to dark and glossy things.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md` (what counts as an unsure spot).
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
