---
id: square-on-wall-focal-error-3pct-at-60deg
title: Square on the wall holds 3 % with a focal length 5 % off, also at 60 degrees
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/calib/directions.rs]
depends: []
added: 2026-12-20
---
Left from straight-on-by-the-rooms-own-edges: with a focal length 5 % off the square's aspect error reaches 4.2 % on a wall turned 60 degrees (directions_tests.rs allows it above 50 degrees) and the diagonals are not checked there; the task asked for 3 %. Polish the focal length or bound the error, and tighten the test to 3 % for aspect and diagonals at every turn. The rig check is tryout/straight-on-square-on-the-slanted-wall.md.

## Docs & ADRs to update

- The page that describes it under docs/, docs/terms.json for new names, CHANGELOG.md.
