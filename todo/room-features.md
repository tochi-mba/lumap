---
id: room-features
title: Name the room's features: ledges, lips, corners, clutter
status: open
priority: 1
area: scan
files: [crates/lumap-vision/src/feed.rs, crates/lumap-app/src/editor/scan/surface.rs]
depends: []
added: 2026-12-08
---
Eight ambient worlds ignored the kitchen worktop's front lip right above the clock and drew the clock frame across it: nothing told them it was there. The scan already sees the room's straight edges in projector pixels (an edge map of white minus black). Find long straight edges and thin bands (a shelf lip, a tile end, a door bevel), name them as features in the scan (/lab/scan/<id>/features.json: kind, outline, normal), show them in the Content step as snap targets and 'put light here' suggestions, and mark lumpy areas (clutter on a worktop) as keep-dark. Done: the lip above the clock comes up as a ledge feature without hand measuring.
