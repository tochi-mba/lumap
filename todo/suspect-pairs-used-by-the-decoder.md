---
id: suspect-pairs-used-by-the-decoder
title: The decoder trusts a suspect stripe pair less and uses the nearest white and black
status: open
priority: 3
area: scan
files: [crates/lumap-session/src/scan/verify.rs]
depends: []
added: 2026-12-20
---
ScanSession::suspect_pairs() and the baselines snapshots are recorded but no stage reads them. The decoder should weigh a suspect bit lower and take the white and black nearest in time for each pair. Also split crates/lumap-vision/src/shift.rs (998 lines) into shift/ecc.rs first, since any change there passes the length limit.

## Docs & ADRs to update

- docs/plans/one-scan.md if behaviour changes; none for tests only.
