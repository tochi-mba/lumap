---
id: look-the-paper-door
title: New look: The paper door, lamplit paper with people walking behind it
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: The door turns to lamplit paper, and people walk about behind it.

The moment: The music stops, and a shadow comes close, grows sharp and leans in to listen.

How it works: A warm paper grid is lit to the door's edges. Behind it silhouettes pass: somebody
with a tray, a child with a balloon, a cat that stops and looks at you. Real shadow rules sell it:
near the paper a figure is small and sharp, near the lamp it is large and soft. Now and then a
hand slides along the top of a panel. With music the figures sway, and one comes to the paper in a
quiet passage. With none, somebody passes every 20 to 40 seconds.

Settings: how busy the house is (0 to 1, default 0.4, the dial); lamp tint (default warm white);
speed (0.5 to 1.5, default 1); Move with the music (on).

Built from: `cover` for edges of any softness, `off_line` for limbs, a baked grid and paper grain.

Hard part: a walk that looks like a walk. Use a side view only, six joints, feet that never slide,
and loose robes that hide the legs. The cat is easier: build it first.

Done when: a test shows a planted foot moves less than a pixel until it lifts; renders show a near
figure sharp and a far one soft.

Cost: light. One baked sheet and one or two figures in their own boxes.

Size: medium. Wow: 4.
