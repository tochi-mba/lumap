---
id: look-koi-under-the-table
title: New look: Koi under the table, fish that turn at the table's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: The table top is a dark pond, and slow orange fish turn at its real edges.

The moment: The song starts, and one comes up, breaks the surface with a ring, and rolls over
gold.

How it works: Five to nine koi swim long smooth curves that stay inside the surface. Each body is
eight points that follow the head a moment late, so it bends the way a fish does. Orange and white
patches differ on every one. Fish keep clear of any pin on the surface, so a pin called "bowl"
where the fruit bowl stands makes them swim round it. Rings spread when one rises: on a beat with
music, now and then without. Late at night they slow and gather.

Settings: fish (3 to 12, default 7, the dial); speed (0.3 to 2, default 0.8); tint of the water's
glints (default moonlight blue); Move with the music (on).

Built from: `Surface::pins`, `hash` for the patches, the rings in `nature.rs`, `Canvas::around`.

Hard part: many tables are varnished and throw the light on to the wall. The blurb says matte
tables, or put a cloth on. Keep black patches small: they show the table, not a black fish.

Done when: a test shows no part of any fish crosses the edge or comes within a hand of a pin over
ten minutes; a render is recognised as fish.

Cost: light. About seventy small discs and a few rings.

Size: medium. Wow: 4.
