---
id: look-who-lives-in-the-wardrobe
title: New look: Who lives in the wardrobe, its front cut away and small people inside on your time
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: [looks-know-hour-beat-and-dial]
added: 2026-12-15
---
Pitch: The front of the wardrobe is cut away and small people are living inside it, on your time.

The moment: Put music on and every floor dances, except the man downstairs, who bangs on his
ceiling with a broom.

How it works: The surface divides into rooms by its shape: one column of four for a door, two rows
of five for a wide front. Each room is a lit box with two or three pieces of furniture and one
resident in silhouette. The hour decides who is cooking, reading, bathing or asleep, and which
lamps are out. At three in the morning one window is lit and a cat walks the roof. With music the
residents bob on the beat and the broom goes up on every fourth. With no music they just live.

Settings: time of day (follow the clock, or held at one hour; default follow, the dial); lamp tint
(default warm); speed (0.5 to 2, default 1); Move with the music (on).

Built from: the hour part, `hash` for who lives where, `Canvas::around` for figures, the beat
count.

Hard part: it is a lot of drawing. Ship four rooms and four people first and add more later.
Figures must be about 25 projector pixels tall or they turn to mush, so never more than ten rooms.

Done when: with the clock held at 08:00, 20:00 and 03:00 three renders are plainly different; a
test shows an empty room is never lit.

Cost: light to medium. Rooms are baked and redrawn only when a lamp changes; only the figures are
drawn each frame.

Size: large. Wow: 5.
