---
id: extra-cameras-check-lens-on-edges
title: Extra cameras check their lens bend on straight edges too
status: later
priority: 3
area: scan
files: [crates/lumap-session/src/scan/multicam.rs]
depends: []
added: 2026-12-20
---
multicam.rs (about line 257) calls fit_from_scan without a photo although the extra camera's white frame is there, so only the main camera gets the plumb-line check. Pass the photo. Parked with the other several-camera work until asked for.

## Docs & ADRs to update

- docs/rig/scan-details.md and docs/plans/one-scan.md where a person would notice; CHANGELOG.md.
