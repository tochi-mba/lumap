---
id: room-something-big-swims-past
title: New room effect: Something big swims past, behind your wardrobe, lamp and shelf
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---
Pitch: A whale half as wide as the room glides along the wall and passes behind your wardrobe,
your lamp and your shelf.

The moment: The head goes in behind the real wardrobe and comes out the other side while the tail
is still going in.

How it works: The scan says what stands off the wall. The animal is drawn only on what lies
behind, so it is cut exactly along the real edge, which is right from every seat. As it passes, a
thin rim of its light catches the edge of whatever is in front. It is a spine with a slow wave
running down it, drawn as ribs and rows of dots of light, never a filled body. One crossing takes
about a minute. Anyone standing at the wall is in front of it too, with no camera and no delay.
Music: its strokes follow the loudness of the bar. Flat wall with nothing standing out: it dives
behind the longest ledge line and surfaces at the next. No scan: it crosses in front of
everything.

Settings: Who (whale, ray, shoal); size (0.2 to 0.8 of the width, default 0.5); how often (always,
to every 10 minutes, default every 2); colour.

Built from: `RoomFields::relief`, `steps_proj`, `edge_dt`; the fallback pattern of `Ground` in
`crates/lumap-vision/src/room_fx/topography.rs`.

Hard part: The relief is smoothed, so its border is a few px off the real edge and the cut would
look sloppy. Use the unsmoothed layer and pull its border to the nearest scan edge within 6 px.

Done when: No lit pixel falls on the near things (test), and on the wall the cut is within 3
projector px of the real edge.

Size: medium. Wow: 5.
