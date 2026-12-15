---
id: game-light-hides-behind-objects
title: Light Chase's light runs along the room's real edges and hides behind real things; portals open at corners
status: open
priority: 3
area: game
files: [crates/lumap-core/src/arcade/chase/mod.rs, crates/lumap-core/src/arcade/room.rs, crates/lumap-core/src/arcade/mod.rs]
depends: []
added: 2026-12-15
---
What is left of 'the room is the level'. Done already: crates/lumap-core/src/arcade/room.rs gives the games the scanned ledges, the clutter that stays dark and the clearest places; Mote Fetch runs on the ledges and Room Breaker's ball bounces on them.

Wanted: in Light Chase the light may run along a scanned ledge or a surface's outline, and go out behind the clutter (StageFeature with keep_dark) and come out at its other side, so it has to be guessed. In Room Breaker a pair of scanned corners (kind corner) is a pair of portals when no surface has that role. Both only with a room scan, and off with 'Use only my surfaces'. The scan's score is the edge's length over the picture's width, not how sure it is.

Done when: a test kit with one clutter box between two surfaces has the light unseen and not to be caught while it is inside the box and seen again after; a kit with two corners and no portal surface has two portals.
