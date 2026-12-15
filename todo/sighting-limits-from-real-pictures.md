---
id: sighting-limits-from-real-pictures
title: Set the limits of the does-it-see-the-wall check from recorded pictures of real rooms
status: open
priority: 2
area: vision
files: [crates/lumap-vision/src/sighting/follow.rs, crates/lumap-vision/src/sighting/place.rs, crates/lumap-vision/src/sighting/tests.rs]
depends: []
added: 2026-12-15
---
The check (crates/lumap-vision/src/sighting/) was built and tested with made-up pictures only. Wanted: pictures of real rooms taken while the patchwork runs (a phone and a webcam, facing the wall and the sofa, at night and in daylight, with a television on), and FOLLOWS, EACH, FITS, CLEARLY and FLOOR set from them. Also run the ignored test ten_thousand_rooms_without_a_false_yes once. Done when the limits are written down with the pictures they came from, and on the rig a phone turned to the sofa reads Does not see it and one turned back reads Sees all of it.

Note (2026-12-15, todos/camera): The edge limit SHARP was set from 300 made-up rooms: light thrown back 0.62 at most; 4 of 150 blurred projections were lower and 14 had too few edges in view, so they read cannot tell. Real blurred pictures should settle it.
