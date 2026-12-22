---
id: lens-centre-moves-on-band-noise
title: Stripe-band noise may move the centre of the lens's bend
status: open
priority: 3
area: scan
files: [crates/lumap-vision/src/lens.rs, crates/lumap-vision/src/lens/tests.rs]
depends: []
added: 2026-12-22
---
refine_lens_f_tests (crates/lumap-vision/src/lens.rs) moves the bend centre when an F-test at 1 % says two more numbers earn their keep. The test counts every reading as erring alone, but readings 8 px wide err together along whole rows, so it is easier to pass than 1 %. Found 2026-12-22 while writing band-noise-k2-guard-test, by a throwaway Python copy of the fit and NOT by running lumap: the test room of lens/tests.rs with k1 0.03, 8 px bands and one misread in 10 (make_room(id.with_k1(0.03), 3, Some(10))) gives F 4.92 where 4.61 is needed, and the centre goes from (160, 90) to (148, 85.2). With one in 20, or none, it stays (F 2.17 and 1.75). First confirm it with that call in a Rust test. If it is so, make the test count bands that err together as fewer readings, or say in a comment why one room in many is acceptable; a real shifted centre must still be found, with a test. Done: that room keeps its centre and multi_plane_room_and_plumb_edges_recover_k1_0_03_and_relief still passes. No UI.

## Docs & ADRs to update

- CHANGELOG.md if the fit changes; no page, nothing on screen changes.

Note (2026-12-22, w4/lens-centre-moves-on-band-noise): Written 2026-12-22, not built or run: see docs/plans/untested/lens-centre-moves-on-band-noise.md
