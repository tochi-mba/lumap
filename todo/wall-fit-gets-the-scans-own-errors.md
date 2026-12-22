---
id: wall-fit-gets-the-scans-own-errors
title: A scan hands its errors to the wall fit
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-session/src/scan/light.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-vision/src/screen.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

`screen::wall_with_errors` fits the main wall with every reading weighed by its own error, across and down, and is tested on made readings and the drawn rooms. The app does not reach it: `ScanData::derive` (scan/data.rs) still calls `wall_with_lens`, because the error picture is put in after the build (`ScanData::set_light`, called once the wall is there). So nothing a person has is better yet: the work of honest-error-on-every-reading reaches the app with this task and not before.

What: the build, the load and the rebuilds (`RawScan` is made in four places in data.rs) know the scan's `ScanLight::error` before the wall is fitted and pass it on. The error picture must be the one after `forget_moved`, so a reading the median filter replaced counts by its band.

Done looks like: a test builds a scan through the session's own path with a patch that is off and says so, and the wall it keeps lies nearer the truth than with an empty error picture; a scan saved and loaded again keeps the same wall; a scan without the picture keeps today's wall bit for bit. Say what changes in the scan bench's and the session's expected results. UI/UX: none.

Measured 2026-12-22 (`reading_trust_tests.rs`): a wall with a bad quarter that says so lies 0.43 px from the truth instead of 1.30. On the eight drawn rooms that are read, the errors change little either way (room 5: 0.0305 to 0.0317 px, room 11: 0.0333 to 0.0328), because `PLANE_PX` outweighs errors that small. It waits for the coverage bench to pass, since nothing the app does should rest on errors the bench does not vouch for.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
