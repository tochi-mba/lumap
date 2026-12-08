---
id: projector-map-knows-what-it-filled-in
title: The projector map says which pixels the camera saw and which it filled in
status: open
priority: 2
area: scan
files: [crates/lumap-vision/src/correspondence.rs, crates/lumap-vision/src/room_view.rs]
depends: []
added: 2026-12-08
---
ProjectorMap::invert fills projector pixels nobody saw (wall hidden behind something, the projector's own shadow) with a push-pull guess, and nothing marks them. A room view then has to guess them back from cell shapes (room_view::mesh leaves out squeezed and turned-over cells on a step), and surface finding and the projector's-eye photo draw on guesses as if seen. Keep a seen mask (or the fill distance) beside ProjectorMap.cam, leave filled pixels out of a room view's mesh directly, and let other users of the map tell seen from guessed. Done: the room-view golden's left-out band matches the box's hidden wall exactly; tests for the mask.
