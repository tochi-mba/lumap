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
  Fisher error with the swing fitted too, the expected stripe values read between the
  profile's quarter-pixel samples; widened by the fit's reduced chi-square only where that is
  over 2 times the middle one of its 32 px tile; plus a floor per tile from leave-one-out
  residuals against a plane through fitted neighbours, the variance that puts 68.3 % of them
  within one sigma, the plane's own error counted from its neighbours' variances; matching the
  median instead stated the model's misfit, which is bounded and not bell-shaped, about a
  quarter too large), from the band
  (`sqrt((W^2 + S^2) / 12)`) or from a stripe edge (`h / sqrt(3)`, `h = max(2^u, S / 2)`, with
  `2^u` the finest bit read off around it).
- What the error means by kind: a fitted reading's is close to Gaussian (68 % within one
  sigma, 95 % within two); a band or edge reading's is an even spread, so its honest promise is
  that nearly all lie within `sqrt(3)` sigmas. `FLAG_MIXED` (0x80) marks a reading whose two
  axes are of different kinds; the kind kept is the larger-sigma axis's.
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
- How finely: each sigma as `12 * log2(sigma / 0.002)` in one byte, 0.002 px to about
  4700 px at 5.9 % a step. A sharp, bright scan's fits are honestly good to about 0.006 px.
- No scan-format bump: the file is optional; a scan without it behaves exactly as before.

## Alternatives Considered

- Fields on `Correspondence`: every literal in the workspace would change, and every transform
  of the map would have to carry them; rejected for now.
- A fixed calibration factor on the Fisher error: the error left by a blur or slope the model
  has slightly wrong differs from tile to tile and room to room; a measured floor per tile
  follows it. The bench (`reading_error_tests.rs`, twelve drawn rooms) checks the result.
- Widening every fit by its own reduced chi-square (the first version): the remainder a whole
  tile shares is the model's (a blur between the decoder's levels, and the profile table's
  quarter-pixel steps on a sharp stripe), mostly a misfit of shape that moves no reading, and
  what does move readings the floor already measures. The bench's rooms came out two to five
  times over-stated, worst where the stripes were sharpest.
- Keeping sigmas from 0.02 px (16 codes a doubling, up to 1200 px; the first version): on the
  bench's sharpest rooms (blur 0.8 px, swing 120 levels, noise 0.5) the fits' true error is
  0.006 to 0.01 px, and on rooms 1 and 7 (blur 1.2, noise 1) about 0.019 px, so every such
  reading was stored at 0.021 px: rooms 0 and 6 three and two times over-stated (99.5 % and
  97.8 % within one sigma), rooms 1 and 7 a little (73.6 %). Nothing in the fit or the floor
  was at fault there; the four bytes could not hold the answer.
- Using the bit's own reading for `mu` (`exp(-2 z^2)`): circular; the expected value from the
  fitted swing is independent of the noise on that pair.

## Consequences

- A plane fit can weigh by it: `reading_error::trust_at` gives a weight and a limit an axis
  (`homography::PairTrust`), and `screen::wall_with_errors` fits the main wall by them. A
  reading weighs `right / (sigma^2 + 0.5^2)`: the half pixel stands in for the slide neighbours share,
  which no reading's own error holds. Without it one reading good to 0.01 px would outvote
  thousands. Its size is a choice, not a measurement: the slide seen in two saved scans is half a
  camera pixel, about 1.5 projector pixels there.
  The axes are kept apart, because a reading on a stripe's edge is sure across it and may be
  unsure along it. A scan without the layer gives the same wall bit for bit. Every session scan
  path (`ScanData::build_with_light` from `workers::read`, `ScanData::load`,
  `ScanData::rebuild_with_corr`, and `ScanData::shifted`) hands `ScanLight::error` (after
  `forget_moved` or `remap`) into `ScanData::derive` before fitting the wall.
- `Snap to edges` weighs by the larger of the two errors. The app's main wall fit
  (`screen::wall_with_errors`) and the surface finder (`find::in_scan_with_errors` and
  `find::weigh::plane_with_errors`, falling back bit for bit to the finder's existing band
  weight and `near.max(band_width * 0.75)` limit when `cam2proj-error.png` is missing or a pixel
  is `KIND_OLD`), the lens bend and depth relief (`lens::fit_from_scan_with_errors`,
  `lens::ReliefMap::from_corr_with_errors`, `homography::TwoViewRule::relief_with_errors`), the
  local plane maps and outline correction (`outline::local_map_with_errors`,
  `outline::local_map_precleaned_with_errors`, `outline::corrected_with_errors`), and the unsure-
  spot scorer (`doubt.rs` via `reading_error::error_at`) now weigh by each reading's own error,
  falling back bit for bit to bands when `cam2proj-error.png` is absent. Only the merge and
  room-wide solve still need follow-up.
- Errors shared by a whole patch (a slide of the picture, bounced light) do not show in one
  pixel's fit or in a plane through its neighbours; the plan's line-rule check (double every
  sigma when over 2 % of good readings miss their line by 3 sigmas) is still to build
  (`errors-checked-against-the-line-rule`).
- The per-pixel noise from the spread of the frames, and frames kept finer than one level,
  need `camera.rs` to return the spread (`reading-noise-from-the-frames`,
  `photos-finer-than-one-level`); until then the scan's one noise figure is used.
