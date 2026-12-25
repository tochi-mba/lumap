---
id: extra-cameras-check-lens-on-edges
title: Extra cameras check their lens bend on straight edges too
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/multicam.rs]
depends: []
added: 2026-12-20
---
multicam.rs (about line 257) calls fit_from_scan without a photo although the extra camera's white frame is there, so only the main camera gets the plumb-line check. Pass the photo. Parked with the other several-camera work until asked for.

Added 2026-12-22 (to-do review).

Where it lives: `fit_from_scan` and `fit_from_scan_with_photo(corr, photo)` are in
`crates/lumap-vision/src/lens.rs`; the call without a photo is in `crates/lumap-session/src/scan/multicam.rs`.

No UI: nothing a person sees changes, except that an extra camera with a bent lens is
straightened as the main one is.

Done looks like: a test in `crates/lumap-session/src/scan/` gives an extra camera a white frame with bent straight
edges and finds the lens fit using it (the fit differs from the one without the photo and is
nearer the truth). Parked (`later`) until the several-camera work is asked for.

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.

Note (2026-12-22, crew4-extra-cameras-check-lens-on-edges): Written 2026-12-22, not built or run: see docs/plans/untested/extra-cameras-check-lens-on-edges.md
