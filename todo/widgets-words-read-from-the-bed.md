---
id: widgets-words-read-from-the-bed
title: The words of a widget are large and bright enough to read from the bed
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/draw.rs, crates/lumap-sources/src/widget/words.rs, crates/lumap-sources/src/widget/layout.rs]
depends: [widgets-keep-their-colour-when-bright]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run.

Words must be at least 1/12 of the surface's shorter side, larger and brighter than now, and the frame round them (draw_style in widget/mod.rs: hairline corner brackets or a rule) drawn for a wall and not for a card on a screen. Today the title is 0.075 of the shorter side (Boxes::of, under 1/12 = 0.083), most second lines are 0.08 to 0.11 of the words' box with ceilings of 13 to 22 px, and layout lets a line shrink to 8 px before it is cut. On a 4:1 shelf the Timer, the Vinyl platter and the Message board stay small at the left with dark wall to the right of them: use that width.

Brighter words wait for the colour limiter (the to-do before this one), and nothing is ever full white. If the words cannot all be this large, say fewer of them; never cut one.

Done looks like: render tests at three surface shapes (wide, tall, square) per widget kind show no widget smaller than half its surface and no text under the size above (extend widget/shape_tests.rs; its cuts list shows how to watch what layout did); looked at on the wall from 3 m (a try-out card).

## Docs & ADRs to update

docs/design/widgets.md; a tryout/ card; CHANGELOG under Changed.
