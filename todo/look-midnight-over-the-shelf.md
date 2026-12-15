---
id: look-midnight-over-the-shelf
title: New look: Midnight over the shelf, rockets that light the wall around them
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: Rockets go up from the top of the shelf and burst on the wall, and each one lights up the
wall around it.

The moment: It is five to twelve and you notice they are coming faster.

How it works: A spark climbs from the surface's bottom edge on a wobble, slows, and opens into one
of five shapes (ball, willow, ring, crackle, heart). Every burst throws a soft wash of its colour
over the wall that fades before the surface ends and dies away, as a real one lights a house. On
each hour it fires as many as the clock strikes. From eleven to midnight the gap between rockets
shortens every ten minutes, and at twelve there is a two minute finale. With music launches are
timed so the burst, not the launch, is on the beat. With none, one every eight seconds.

Settings: seconds between rockets (2 to 60, default 8, the dial); speed (0.5 to 1.5, default 1);
tint (default white, which keeps the mixed colours); Move with the music (on).

Built from: the hour part, sparks as in `hearth.rs`, `Canvas::around`, the beat count and beat
phase.

Hard part: a wall washing bright on every burst is a flash. Let the wash rise over 0.2 seconds,
hold it to a quarter of full light, and never start more than two a second.

Done when: with the clock held at 12:00 a test counts twelve launches, and never more than three
washes in any second, even in the finale; three renders of one burst.

Cost: light to medium. At most five bursts of eighty sparks at once.

Size: small. Wow: 4.
