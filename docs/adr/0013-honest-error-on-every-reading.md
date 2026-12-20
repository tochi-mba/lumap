# 0013: An error on every reading, kept beside the map

- **Status:** Accepted
- **Date:** 2026-12-20
- **Related todo / PR:** `honest-error-on-every-reading`

## Context

Every later stage of a scan (planes, edges, sizes, proof; `docs/plans/one-scan.md`) weighs
readings. The map had two numbers that were neither an error: `confidence` is brightness, and
`band` (the finest stripes left unread, worse axis) overstates the error of a reading on a wide
stripe's edge, where it is in fact best, and says nothing of a reading the greys placed to a
tenth of a pixel. `Correspondence` is built literally in over a hundred places across the
workspace, many owned by other work.

## Decision

- What a reading carries: `lumap_vision::reading_error::ReadingError`, two sigmas (across and
  down, projector px) and a chance of being wrong (an error over 4 sigmas and over 2 px), with a
  reason. Worked out in the decoder (`graycode_error.rs`) from the fit of `read-the-greys` (its
  Fisher error, widened by the fit's remainder when its reduced chi-square is over 2, plus a
  floor per 32 px tile from leave-one-out residuals against a plane through fitted neighbours),
  from the band (`sqrt((W^2 + S^2) / 12)`) or from a stripe edge (`max(1, S / sqrt(12))`).
- Chance wrong: a Gray bit flip mirrors a reading about that bit's edge, and only that bit tells
  the two places apart, so its chance is the posterior `1 / (1 + exp(2 |o| mu / var))` with `mu`
  the swing times the expected stripe value; bits whose mirror lands within the wrong distance
  are left out (a seam reading near its own bit's edge is not called unsure), and so are bits
  whose mirror lands inside the fit's search window: there the fit's own posterior decides (each
  quarter-pixel step weighs `exp(-dchi2 / 2)`, `dchi2 = oo (c_peak^2 - c^2) / 2`), and its mass
  over 2 px from the peak is the chance. No agreeing neighbour adds one half, a guess the bench
  checks.
- Where it lives: not in `Correspondence` but beside it, as four bytes a camera pixel in
  `Scan::error` and `ScanLight::error`, saved as `cam2proj-error.png`. `ScanLight` already
  travels with the decoder's per-pixel measurements through save, load, shift, turn and
  rebuilds. `reading_error::error_at` answers for any pixel and falls back to
  `ReadingError::from_band` (today's `band_sigma`, both axes) where the layer is missing or a
  reading changed after the decode (`forget_moved`: the median filter, an earlier scan laid
  over, a close-up).
- No scan-format bump: the file is optional; a scan without it behaves exactly as before.

## Alternatives Considered

- Fields on `Correspondence`: every literal in the workspace would change, and every transform
  of the map would have to carry them; rejected for now.
- A fixed calibration factor on the Fisher error: the error left by a blur or slope the model
  has slightly wrong differs from tile to tile and room to room; a measured floor per tile
  follows it. The bench (`reading_error_tests.rs`, twelve drawn rooms) checks the result.
- Using the bit's own reading for `mu` (`exp(-2 z^2)`): circular; the expected value from the
  fitted swing is independent of the noise on that pair.

## Consequences

- Stages three to five can weigh by `ReadingError::weight` instead of `band_weight`; none does
  yet, so no fit changes in this step.
- Errors shared by a whole patch (a slide of the picture, bounced light) do not show in one
  pixel's fit or in a plane through its neighbours; the plan's line-rule check (double every
  sigma when over 2 % of good readings miss their line by 3 sigmas) is still to build.
- The per-pixel noise from the spread of the frames, and frames kept finer than one level,
  need `camera.rs` to return the spread; until then the scan's one noise figure is used.
