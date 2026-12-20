---
id: quiet-phone-frees-its-seat
title: A phone that goes quiet gives its game seat back
status: open
priority: 1
area: remote
files: [crates/lumap-session/src/state/player_seats.rs]
depends: []
added: 2026-12-20
---
Review 2026-12-20 (remote). One phone that joins a wall game and goes quiet pauses it for good: seats are never released and Resume and Restart are paused again on the next tick (player_seats.rs 393-427, 237-245; game.rs 462-472, 379-394). Release a seat silent for about 20 s and run the check while paused. The test at player_seats.rs 588-602 passes while this is broken: make it prove it.

## Docs & ADRs to update

- docs/interactive/phone-remote.md; CHANGELOG.md if a person would notice.
