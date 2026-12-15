---
id: look-pendulum-wave
title: New look: Pendulum wave, twelve weights that fall out of step and back
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: Twelve weights hang from the top of the frame, swing out of step into snakes and double
spirals, and come back into one line.

The moment: Just when it is chaos, it all lines up.

How it works: Each weight hangs from the surface's real top edge on a string whose length sets its
swing. The lengths are the true ones: the longest makes 12 swings in half a minute and the
shortest 23, so they drift apart, make patterns and meet again every 30 seconds. Nothing is faked,
and a viewer who knows the experiment will see that. With music the meeting lands on a beat and
each weight rings brighter as it passes the middle. On a wide shelf there are three sets side by
side, each starting later.

Settings: weights (6 to 18, default 12, the dial); speed (0.3 to 2, default 1); tint (default
amber to blue down the set); Move with the music (off).

Built from: `stamp` in `illusions.rs` for the weights, `off_line` for the strings, the sum in
`Ink::speed_at` (`autoshow/looks.rs`) to fit a round to a song.

Hard part: strings are thin. Draw them faint and two pixels wide, and let the weights, at 5 % of
the width, carry the picture.

Done when: a test shows all weights in line at 0 and 30 seconds, and length growing with the
square of the swing time; renders at 0, 7.5 and 15 s.

Cost: light. Twelve discs and twelve lines.

Size: small. Wow: 4.
