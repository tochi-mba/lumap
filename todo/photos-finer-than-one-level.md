---
id: photos-finer-than-one-level
title: Photos finer than one level
status: open
priority: 2
area: scan
files: [crates/lumap-session/src/camera.rs, crates/lumap-vision/src/image.rs, crates/lumap-vision/src/graycode.rs, crates/lumap-session/src/scan/session_tick.rs]
depends: [reading-noise-from-the-frames]
added: 2026-12-22
---
Split on 2026-12-22 from honest-error-on-every-reading (built: `reading_error.rs`, `graycode_error.rs`, `cam2proj-error.png`, `ScanLight::error`, ADR 0013).

What: average distinct frames and keep fractions of a level, instead of an 8-bit median of any three. Not for normal light, where the noise is under half a level: for daylight and dark things, where stripes are 3 to 8 levels deep and rounding costs up to a sixth of the signal.

How: a frame counts as new only if it differs from the last by more than a few pixels in a sparse sample. Per pixel the mean of the frames within 2 sigma of the median, kept in 16 bits (level times 64). Collect until the standard error is under 0.15 levels, at least 3 and at most 15 frames. In daylight repeat pattern, inverse, pattern, inverse and average the differences, which cancels a slow drift of light. Skip the first frames after a change: the codec sharpens a still picture over the next few. A frame of the previous pattern would poison a mean; the 2 sigma cut guards that. With fewer than 3 distinct frames in the time allowed, today's median.

Done looks like: stripes 4 levels deep with noise 2 decode at least 1.5 times the pixels they do today, in a test; the scan's time in normal light does not grow. On the wall: a daylight scan reads more than the careful scan before it (a try-out card). UI/UX: none, except a longer scan in daylight, which the time shown before the scan must include.

## Docs & ADRs to update

- User documentation pages: `docs/rig/scan.md` (scanning in daylight).
- `docs/plans/one-scan.md`: the line that says what weighs by the error of a reading.
- Docs sync & validation: if words on screen change, `docs/terms.json`, `cargo xtask docs` and `cargo xtask check-docs`.
- Architecture Decision Record: a new `docs/adr/` page for 16-bit photos and what the tape keeps.
- Release notes: `CHANGELOG.md` and `docs/reference/whats-new/` for the version it ships in, only for what a person notices.
- Try-out: `tryout/every-reading-says-how-far-off.md` (add what to look at on the real rig).
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
