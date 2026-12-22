---
id: slide-error-in-every-reading
title: What is left of the picture's slide counts in every reading's error
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/graycode_error.rs, crates/lumap-vision/src/reading_error.rs]
depends: [hold-the-picture-still, one-sided-stripe-pair-gets-its-true-exposure]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

The phone's picture slides by about half a camera pixel between photos. Neighbours share the slide, so no reading's error holds it, and `reading_error::PLANE_PX` (0.5 px, added to every weight in a plane fit) stands in for it. That size is a choice: where a camera pixel is about 3 projector pixels, as in the saved scans, half a camera pixel is about 1.5.

What: once `hold-the-picture-still` measures the slide and takes it out, add the error of its own field to each reading's sigma, and take `PLANE_PX` down to what is left (measure it on the bench and on saved tapes).

Done looks like: the twelve-room bench with a smooth random slide keeps its coverage (68 and 95 % to 5 points) and without one does not change; the drawn rooms' walls lie nearer the truth with the smaller `PLANE_PX`. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan-details.md`, only if a person would see a difference.
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: `docs/adr/0013-honest-error-on-every-reading.md` (its Consequences say what weighs by the error and what does not yet).
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
