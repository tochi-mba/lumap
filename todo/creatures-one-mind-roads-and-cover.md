---
id: creatures-one-mind-roads-and-cover
title: A creature is in one place at a time, walks the room's real edges and hides behind real things
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-session/src/room/whole.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-vision/src/trace.rs, crates/lumap-core/src/pet.rs]
depends: [ledges-that-lean]
added: 2026-12-15
---
Groundwork for every new creature. A room effect runs one thread per projector, and
crates/lumap-session/src/room/whole.rs copies it onto every scanned projector, so a creature made
as a room effect would live on all of them at once.

One mind: its state sits in Runtime (crates/lumap-session/src/room.rs), is stepped once, and each
projector draws only the part that falls on it. A new source kind beside Room, attached the same
way, refused a second surface on the same projector. Use new files: room.rs and pet.rs are close
to the 1000 lines allowed.

Roads: the ledges, lips, corners and peaks of RoomAnchors and the edge chains that trace.rs and
room_fx/kintsugi.rs already walk become one graph. A trip is a list of legs: walk, climb, leap,
hidden. A hidden leg lasts its real length divided by the creature's speed, so it never leaves one
place and comes straight out of another. What it is doing at any hour comes from the date and the
hour, so a restart finds it where it would have been.

Cover: "hides behind" is a list of mapped surfaces, because their outlines are exact. The scan's
own depth is too coarse for a clean cut, so it is the fallback, trimmed to the nearest scanned
edge.

Pool: a projector cannot darken a wall. Anything with a shadow or a dent carries its own soft
patch of light, fading to nothing over at least 120 projector px and stopping at the room's depth
steps; the shadow is the part left out.

Lamp: a pin named lamp, or the located controller. The controller is located once and not
followed, so a piece must offer Locate again.

Done when: a test with two projectors shows one creature drawn once, crossing from one to the
other with no gap or double; a test walks a thousand trips and finds no leap that the graph does
not allow; hidden legs last as long as the walk would.
