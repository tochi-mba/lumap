---
id: widgets-skip-letters-the-font-lacks
title: A letter the wall cannot draw is left out and named, never shown as a box
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/status/canvas.rs, crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs]
depends: [widgets-sharp-at-the-projectors-size]
added: 2026-12-22
---
Split out of widgets-drawn-for-the-wall on 2026-12-22 (that one gave widgets their surface's shape and the kept still layer). Lines checked against the code that day; nothing was run.

A letter the built-in font lacks prints as a box. Where it happens: Canvas::text (crates/lumap-sources/src/status/canvas.rs:478, the glyph at line 494) and Canvas::measure (line 572, the glyph at 577) use whatever glyph_id gives, and for a letter the font lacks that is glyph 0, the box. Both must skip it alike, or the words are measured wider than they are drawn. The clocks, Device status and Now playing draw through the same canvas and get the same cure.

In the inspector, a letter that cannot be drawn is said in words with the next step: "The wall cannot draw these letters: <list>. They are left out. Pick another font or change the words." There is no font to pick today, so either leave that half out or do it after there is one. The new line has an accessible name. A line made only of letters that are left out must not leave an empty wall without a word in the inspector.

Done looks like: a test that a string with a letter the font lacks draws no box (the picture is the one of the string without it) and that the inspector names the letter, through the real panel. every-alphabet-and-emoji is the larger cure (more fonts) and comes later.

## Docs & ADRs to update

docs/design/widgets.md, docs/design/clocks.md; CHANGELOG under Fixed.
