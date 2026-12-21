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

## Docs & ADRs to update

- CHANGELOG.md if a person would notice; the page that describes it.
