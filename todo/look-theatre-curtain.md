---
id: look-theatre-curtain
title: New look: Theatre curtain, velvet that opens on whatever is beneath
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: Heavy red velvet hangs over the door, and somebody behind it is looking for the gap.

The moment: Press play and the curtain sweeps open on whatever you put beneath it. Stop, and it
falls shut.

How it works: Deep folds hang from the real top edge and end in gold fringe at the bottom. They
sway a little, and a bulge travels along as a hand feels its way. With music the two halves gather
to the sides and the middle is clear, so the look on the surface underneath shows through; with
nothing beneath there is a warm spotlight and a pair of shoes. When the song stops they close.
With no music at all it opens for a minute in every three.

Settings: how far it opens (0 to 100 %, default 80, the dial); velvet tint (default deep red);
sway speed (0.3 to 2, default 1); Move with the music (on).

Built from: the clear parts, `AudioPulse::bass` for the opening. It also gives every other look an
entrance, and `/source/<id>/dial` lets a cue pull it.

Hard part: dark red throws little light, and the folds vanish on dark furniture. Keep the fold
tops near full brightness and the valleys black, and lift the red towards white as `content.md`
advises. The look cannot tell whether anything is beneath it, so the spotlight is a choice at the
dial's far end.

Done when: a test shows alpha 0 in the opened middle and the look beneath unchanged there; renders
closed, opening and open at door and wall shapes.

Cost: light. The shade is worked out once per column, not per pixel.

Size: small. Wow: 4.
