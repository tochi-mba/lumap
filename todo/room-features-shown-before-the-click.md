---
id: room-features-shown-before-the-click
title: Edges in the room are shown before the click, and each one is a switch
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/steps/content_features.rs, crates/lumap-session/src/state/objects.rs, crates/lumap-vision/src/room_features/mod.rs]
depends: []
added: 2026-12-15
---
The owner, looking at Design's list 'Ledge 1 on left' to 'Ledge 8 on left': how would I know where it is going to put the light from words alone, and why does a second click not turn it off? The list must show every edge on the room's own photo and, while pointed at, on the real wall; each row must be a switch whose state is read from the show; names must say what and where; and only edges worth lighting may be listed first. Done when on then off leaves the show exactly as it was, the glow on the wall never stays behind, and no two controls in the section share a name.
