---
id: atmosphere-cards-read-across
title: The Atmosphere cards put their words under the name, not beside it
status: open
priority: 3
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient/studio.rs]
depends: []
added: 2026-12-15
---
Seen in a drawn picture of the Ambient page at 1400 x 860: the card Vinyl listening room writes its description one letter to a line and is taller than the window, and the others break words in the middle (Candleli-ght).

Why: studio.rs draws the cards in an egui Grid, whose cells lay out left to right, and the frame in card() takes that over. The button comes first, and the description gets what is left of the width. Wrapping the two in ui.vertical puts the words under the name, as the comment in the code means it.

Done when: in a UI test at 1400 and at 900 wide every description starts below its button, and no card is taller than 120 points.
