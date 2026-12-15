---
id: ledges-that-lean
title: Find the real shelves: a ledge may lean, and keeps its two real ends
status: open
priority: 1
area: vision
files: [crates/lumap-vision/src/room_features/mod.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-vision/src/room_fields/mod.rs]
depends: []
added: 2026-12-15
---
Fault, seen in the code: scan_horizontal in crates/lumap-vision/src/room_features/mod.rs only accepts
an edge that stays on one exact pixel row for 6 % of the picture (115 px of 1920), and
scan_vertical the same for one column. A projector is hardly ever square to the room, so a real
shelf leans by a few pixels and is never found. A Python copy of the rule on five real saved scans
found no level ledge in any of them, while the same pictures hold 10 to 14 straight lines that
long when a line may lean up to 20 degrees.

What the user meets: Cascade and pool has no pools, the fireflies have no shelves to sit on, 'Put
light here' lists no ledges, and half of the new library ideas would have nothing to stand on.

Do: find ledges and uprights from straight runs that may lean (the edge chains trace.rs walks, or
the segments of features/), up to about 20 degrees from the room's own level (the commonest
near-level direction of the scan, not the pixel rows). Keep both real ends and the angle in Rail,
instead of the middle of a box. Lips and corners follow from the ledges as today. Keep the list
short and ranked as now.

Done when: a test on the synthetic room with the projector turned 4 and 12 degrees names the same
shelf it names when square, with its ends within 4 px; the effects that read ledges draw along the
leaning line; and, on a real scan, Room features lists the shelf.
