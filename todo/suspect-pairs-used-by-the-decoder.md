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

Where it lives (checked 2026-12-22): `ScanSession::suspect_pairs()` is in
crates/lumap-session/src/scan/story.rs; the checks that mark a pair are in
crates/lumap-session/src/scan/verify.rs; the decoder is crates/lumap-vision/src/graycode.rs with
crates/lumap-vision/src/graycode_softread.rs; crates/lumap-vision/src/shift.rs is 998 lines, two
under the limit of `cargo xtask file-lengths`.

What a person notices: a scan where the phone stuttered or the light changed for one photo gives
holes or a wrong strip on the wall. With this, that one photo counts for less and the rest of the
scan carries it.

Done looks like: a test in lumap-vision spoils one stripe pair of a synthetic scan (as
crates/lumap-vision/src/testroom makes them) and shows fewer wrong readings with the pair marked
suspect than without; a scan with no suspect pair decodes to exactly the same map as before; a
session test shows the white and black nearest in time being the ones used for each pair.

UI/UX: No UI: nothing a person presses or reads changes, and the scan takes no longer. The finish
sheet's *What went wrong* overlay may show less. docs/plans/one-scan.md gets the line. CHANGELOG
only if a measured scan improves.

Split when taken: (1) move the ECC part of shift.rs to shift/ecc.rs, no behaviour change, tests
green. (2) the decoder reads `suspect_pairs()` and the baselines.

## Docs & ADRs to update

- docs/plans/one-scan.md if behaviour changes; none for tests only.
