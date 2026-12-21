---
id: night-layer-in-a-room-started-live
title: Evening sleep and Path Light in a room that starts live
status: open
priority: 2
area: ambient
files: [crates/lumap-session/src/state/ambient_night.rs]
depends: []
added: 2026-12-21
---
Owner's decision. night_layer returns None in show mode (da994f28). A room started with the computer is live (start_up enters show mode), so its Evening sleep and Path Light never show, while docs/ambient/day-parts.md says the glow comes over the show or the ambient scene. Either allow the night layer when no show has the room, or change the page. The Path Light tests were moved to Preview on the wall on 2026-12-21 so they test what exists.

## Docs & ADRs to update
docs/ambient/day-parts.md
