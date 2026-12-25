---
id: finder-weighs-by-each-readings-error
title: Found surfaces are placed by each reading's own error
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/find/mod.rs, crates/lumap-session/src/scan/data.rs]
depends: [wall-fit-gets-the-scans-own-errors]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

The plane that carries a found outline from the camera to the projector (find/mod.rs, about line 265) weighs readings by `band_weight` and lets them miss by `band_tolerance`. `find::from_camera` has to be given the error picture; its caller is `ScanData::derive`.

How to weigh: `reading_error::trust_at` gives a `homography::PairTrust` (a weight and a limit an axis) from the scan's error picture and falls back to the band, exactly as before, where a scan has none. An old scan must come out bit for bit as it does today, with a test like `a_scan_without_errors_gives_the_very_same_wall` in `reading_trust_tests.rs`.

Done looks like: a found surface over a patch with known bad readings that say so has its corners measurably nearer the truth than by bands (state both numbers in the test), and the finder's present tests keep their results. UI/UX: none; surfaces sit closer on dark and glossy things.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
