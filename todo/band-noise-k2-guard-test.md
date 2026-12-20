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

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.
