---
id: scan-adopted-only-where-it-was-made
title: A scan that finishes in another show, or during a show, is not taken in
status: open
priority: 1
area: scan
files: [crates/lumap-session/src/scan/adopt.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (vision and scan). adopt (adopt.rs 96-155) has no root guard and ignores edit returning false (app placed_check.rs 19-27). Add the guard and put scans only when the edit was taken. Also: Apply corrections on a stale alignment report indexes a cut-out out of range and aborts (lumap-vision align/surface.rs 264-273): recompute the outline and refuse when it changed.

## Docs & ADRs to update

- docs/rig/scan-details.md; CHANGELOG.md if a person would notice.
