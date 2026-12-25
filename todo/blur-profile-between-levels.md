---
id: blur-profile-between-levels
title: Choose the blur profile between levels, not at the nearest level
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/focus.rs]
depends: []
added: 2026-12-21
---
Found 2026-12-21 with the reading-error bench. The fit uses one of eight fixed blur levels (BLUR_SIGMAS, best_sigma_index) and a camera-pixel width rounded to 0.5 px (graycode_softread.rs ProfileCache). A real blur between levels (1.6 or 2.5 px) gets a profile that is too blurry, so its slope is too shallow and the fit's own error is overstated: in bench rooms 8 and 10, tiles with no floor have 72 % within one sigma. Interpolate between the two nearest levels or fit the blur per tile, and judge it with the bench's tiles that have no floor.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `BLUR_SIGMAS` (about line 386) and `best_sigma_index`
(about 498) in `crates/lumap-vision/src/focus.rs`; `ProfileCache` in
`crates/lumap-vision/src/graycode_softread.rs` (about 233); the bench is
`crates/lumap-vision/src/reading_error.rs`, `reading_error_tests.rs` and `scan_bench/`.

Done looks like:
- A unit test with a made blur of 1.6 px and one of 2.5 px: the profile chosen is within
  0.1 px of the true blur (today it is a whole level off).
- On the bench's tiles with no floor in rooms 8 and 10, the share within one sigma moves
  from 72 % toward 68 % (the honest value); write the number before and after in the pull
  request, from one run of the same test.
- Readings with a blur that is exactly on a level do not change.
- Scan time on the bench room does not grow by more than 5 %: measured, written down.

No UI: nothing a person presses or reads changes. What they may notice is the scan being a
little surer of sharp edges on a soft projector. `docs/rig/scan-details.md` gets a line only
if it describes the eight levels today (grep it); CHANGELOG under Changed if the bench
number moved.

Size: one change.

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.

Note (2026-12-22, crew4-blur-profile-between-levels): Written 2026-12-22, not built or run: see docs/plans/untested/blur-profile-between-levels.md
