---
id: look-will-it-hit-the-corner
title: New look: Will it hit the corner?, a badge that bounces inside the door's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: A smiling badge bounces round inside the door's real edges, and nobody can stop watching
for the corner.

The moment: It goes exactly into the corner, and the whole room shouts.

How it works: The badge moves in straight lines and bounces off the surface's true edges, changing
colour each time. The path is chosen with whole numbers so it does hit a corner, dead on, once
every few minutes, with several near misses before it. When it hits, light runs out along both
real edges from that corner and confetti falls. Its face follows the action: it looks where it is
going and winces on a near miss. With music it blinks on the beat. With none it needs nothing.

Settings: minutes between corners (1 to 10, default 4, the dial); speed (0.5 to 2, default 1);
first colour (default signal green); Move with the music (off).

Built from: one shape drawn with `Canvas::around`, the border measure of `EdgeChase`, the petals
of `seasonal.rs` as confetti.

Hard part: the corner of the mapped surface must be the corner of the real door, so this shows up
a careless fit. Keep the badge a hair inside, and have the blurb say to line the corners up first.

Done when: a test shows the badge touches a corner to within half a pixel at the set time for
square, tall and wide shapes, and never leaves the surface.

Cost: next to nothing. One badge.

Size: small. Wow: 4.
