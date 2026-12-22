---
id: lens-and-relief-weigh-by-each-readings-error
title: The lens bend and the depth relief use each reading's own error
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/homography.rs, crates/lumap-session/src/scan/data.rs, crates/lumap-app/src/editor/panels/scan/next_look_decide.rs]
depends: [wall-fit-gets-the-scans-own-errors]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

Four places still use `Correspondence::band_sigma` or `band_weight`: `extract_fine_samples` and `fit_flat_wall_inner` in lens.rs, `TwoViewRule::relief` in homography.rs (the relief's error and its misread flag, `line_err_px > 3 * band_sigma`), and next_look_decide.rs. band_sigma is never under 1 px, so a misread 2 px off its line on a wall read to 0.1 px is not flagged today.

Mind: `extract_fine_samples` keeps the readings of band 4 and under; by errors it should keep the surest share. `own_error` in lens.rs takes its size from the weights, so the 0.5 px that `trust_at` adds for the plane must not be counted twice. The flag needs each axis's sigma turned onto the line's normal, and must allow for the slide the photos still have (`PLANE_PX`), or half a good wall is flagged.

How to weigh: `reading_error::trust_at` gives a `homography::PairTrust` (a weight and a limit an axis) from the scan's error picture and falls back to the band, exactly as before, where a scan has none. An old scan must come out bit for bit as it does today, with a test like `a_scan_without_errors_gives_the_very_same_wall` in `reading_trust_tests.rs`.

Done looks like: on a drawn room with a known bend and a patch of bad readings that say so, the bend is nearer the truth than by bands (state both), and the share of true misreads flagged goes up with no more good ones flagged. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet). ADR 0010 if the misread rule changes.
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
