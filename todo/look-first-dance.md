---
id: look-first-dance
title: New look: First dance, two pairs of glowing footprints find each other and waltz
status: open
priority: 3
area: library
files: [crates/lumap-session/src/pulse.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: Two pairs of glowing footprints find each other on the floor and waltz.

The moment: A few minutes in, a small set of paw prints runs straight through the middle of it.

How it works: One pair of prints starts at each end, gold and silver, stepping closer, then they
dance: a true box step turning slowly round the surface, each print glowing as a foot lands and
fading over four beats. On a wall or a door they dance straight up it and across, which is
funnier. With music each step lands on a beat, counted in threes or fours. With none they keep a
slow 90 steps a minute.

Settings: dance (waltz in three, slow dance in four, cha-cha; default waltz, the dial); speed
without music (0.5 to 2, default 1); tint of the first pair (default gold); Move with the music
(on).

Built from: the beat count, `Canvas::around` with one shoe shape, `BEAT_GAP_LEAST` in
`crates/lumap-session/src/pulse.rs` for how often steps can come.

Hard part: a song does not say whether it is in three. Let the user choose, and never guess. Songs
over 180 beats a minute are answered every other beat, so steps must come from the count, not from
a tempo.

Done when: a test shows left and right feet always take turns and no print leaves the surface; a
person can stand on the gold prints and dance it.

Cost: light. Never more than 24 prints.

Size: small. Wow: 4.
