---
id: depth-round-the-lamp
title: New 3D piece: Round the Lamp, moons that go behind a real object and cross in front
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/illusion.rs, crates/lumap-sources/src/bands.rs, crates/lumap-session/src/room.rs, docs/design/creatures-and-illusions.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---
Pitch: A ring of small moons circles a real object in your room, passing behind it, coming out,
and crossing in front of it.

The moment: A moon crosses the front and slides over the real lamp's own curved side. Then you see
that each has its proper phase: full when it is behind, a thin crescent when it passes between you
and the lamp, because the lamp is their sun.

How it works: Five to nine balls on one or two tilted circles round a chosen surface. Behind the
object they are cut by its outline; in front they are drawn onto it, dark side toward you with a
lit rim, and a small shadow runs across the object under them. The object itself is given a soft
glow from inside, so it is the source of all the light. A little growing and shrinking helps, and
the cutting does most of it. Each moon answers a slice of the music by swelling, and on the last
beat of a phrase they line up. At midnight they all go behind the lamp, one after another, and
stay there until the next evening. A located controller pulls the ring out of round as a heavy
thing would. With no scan, any mapped round surface will do. With no music it simply turns.

Settings: Object, a surface. Moons, 3 to 12 (7). Ring, 1.2 to 3 times the object's width (1.8).
Turns a minute, 0.5 to 8 (2).

Built from: the globe's lit shading in `crates/lumap-sources/src/illusion.rs`, the surface's
outline as cover, `crates/lumap-sources/src/bands.rs`.

Hard part: pale lamps blow out. Cap the light on the object at about a third, as `content.md`
found, and let the crossing moon be a dark disc with a bright rim.

Walking away: behind and in front stay true from everywhere, since the real lamp does the hiding.
The ring slides sideways behind a lamp standing 15 cm off the wall, by 7 cm at 25 degrees, so it
looks centred to about 25.

Done when: a test follows one moon through a turn and finds it hidden, in front and beside in the
right order with the right phase; the light inside the object's outline never passes its cap.

Size: medium. Wow: 5.
