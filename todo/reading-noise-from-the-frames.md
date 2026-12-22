---
id: reading-noise-from-the-frames
title: Each pixel's own noise is measured from the photos behind it
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/camera.rs, crates/lumap-session/src/scan/session_tick.rs, crates/lumap-session/src/scan/workers.rs, crates/lumap-session/src/scan/extra_cams.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-vision/src/graycode_error.rs]
depends: [one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

A photo of a pattern is the median of 3 to 7 frames, and `camera::median` drops their spread, so every reading's error uses one noise figure for the whole scan.

What: `median` stays for its other callers; the scan gets the spread as well, a level a pixel, with a floor of 0.5 levels (the plan's figure) and the rounding of 8 bits. Frames a codec repeats are the same picture, not proof of no noise: count a frame only when it differs from the last. The decoder takes the noise per pixel and photo, widened as today where `P/g + Q/h` misses `white + black`. Without a spread (tapes, old callers) the scan's one figure stays.

Done looks like: a drawn room whose noise is three times as high in one patch keeps the coverage of the twelve-room bench (`reading_error_tests.rs`: 68 and 95 % to 5 points) inside the patch and outside it, and fails that today; a pixel three equal frames saw does not claim to be noiseless. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
