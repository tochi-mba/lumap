---
id: band-noise-k2-guard-test
title: Stripe-band noise never adds a second bend term to the lens
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/lens/tests.rs]
depends: []
added: 2026-12-20
---
The F-tests that admit k2 and a moved bend centre (lens.rs refine_lens_f_tests) are tested as arithmetic only. Add a room with 8 px bands and no bend and assert k2 stays 0 and the centre stays put, so correlated band noise is proven not to pass the test.

Review 2026-12-22 (detail and UI/UX added; nothing above was changed):

Where it lives (checked by grep): `refine_lens_f_tests` is in
`crates/lumap-vision/src/lens.rs` (about line 567); the helpers `make_room(lens, band,
mis_mod)` and `make_room_marked` in `crates/lumap-vision/src/lens/tests.rs` already build a
room with stripe bands, so the new test is a few lines beside
`synthetic_barrel_distorted_scan_straightens_within_half_pixel`.

Done looks like: one test, a room with 8 px bands and no bend, through the same public
function a scan calls, asserting k2 is exactly 0 and the bend centre is where it started.
The test must be able to fail: check it by forcing the F-test to pass once and seeing it go
red, and say so in the commit. If it fails as written, the lens fit has a fault: fix that in
the same change or add a task, do not loosen the test.

No UI: nothing a person sees changes; this is a test for the scan's lens fit. No docs or
changelog line unless the fit itself is changed.

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.

Note (2026-12-22, crew4-band-noise-k2-guard-test): Written 2026-12-22, not built or run: see docs/plans/untested/band-noise-k2-guard-test.md
