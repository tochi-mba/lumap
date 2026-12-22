---
id: one-sided-stripe-pair-gets-its-true-exposure
title: A camera that sees one side of the widest stripe still reads the scan
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/exposure_solve.rs, crates/lumap-vision/src/exposure.rs, crates/lumap-vision/src/exposure_tests.rs, crates/lumap-vision/src/reading_error_tests.rs]
depends: []
added: 2026-12-22
---
Held by the lead's exposure builder; closes with the lead's CI-fix commit. Do not build it from this to-do.

`reading_error::tests::every_reading_s_error_is_honest_on_twelve_drawn_rooms` fails: the decoder reads nothing, or nearly nothing, in rooms 0, 2, 4, 6 and 12 (valid 0.000, 0.043, 0.007, 0.000 and 0.015), while the other eight keep their coverage. It fails the same on 2a3dcdf, before anything weighed by the errors.

Why (measured in rooms 0 and 4 by printing `Exposure::gains` over the true ones; the other three were not looked at photo by photo): every gain is right to 1 % but those of one pair, photos 18 and 19, which came out 0.200 and 1.800 in room 0, 0.498 and 1.493 in room 4. Those rooms show the camera only one side of the widest stripes down (rows 6 to 60 at most of 128), so in that pair one photo is dark all over and the other bright all over. The likely place is `exposure_solve.rs`, which came in with 2ca561a: two flat photos cannot tell their two gains apart, and `Solver::balance` then makes them equally bright. On a real rig that is a camera that sees half of the projection.

What: a pair whose photos are flat, or whose two gains cannot be told apart, takes its gains from its neighbours (or from white and black) instead. Do not change the rooms or the bench's limits: they are what found it.

Done looks like: the bench passes on all its rooms as it stands; a test in `exposure_tests.rs` with a camera that sees one side of the widest stripe gives that pair its true gains to 2 %; the dim-room and full-picture tests of 2ca561a still pass. No task that uses the errors of a reading may start before that: they all wait for this one. UI/UX: none.

## Docs & ADRs to update

- User documentation pages: none expected; `docs/reference/troubleshooting.md` if it names scans that see only part of the picture.
- Architecture Decision Record: none expected.
- Release notes: `CHANGELOG.md`: a scan reads when the camera sees only part of the projection.
- Implementer note: keep this list current; add any page, ADR, picture or card found while building.
