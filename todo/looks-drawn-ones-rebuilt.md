---
id: looks-drawn-ones-rebuilt
title: Anniversary drawn properly: hearts that look like hearts
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/looks.rs, crates/lumap-sources/src/generator/hearts.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22. It named five looks; the other four are to-dos of their own now
(looks-kaleido-coloured-glass, looks-disco-five-hues, looks-plasma-in-colour,
looks-radar-fault-found). This one is "Anniversary" (`GeneratorKind::Hearts`): the hearts look like
molars. Draw a true heart outline (two round lobes, one point), large enough to read at 3 m.

What is wanted around it.
- The name on the tile, the category, the settings and the OSC addresses stay as they are. A show
  saved before this opens with the same look on the same surface, drawn better: say so in the
  `CHANGELOG.md` line.
- The stills in the README and on the site do not follow by themselves: run `render_look_previews`
  (`crates/lumap-sources/src/generator/looks.rs`), look at the sheet, commit the image.
- Nowhere more than three rises of light in a second, no large area at full white, 8 ms a frame at
  1920x1080 (`generator_costs` in release, before and after), and `generator/flash_tests.rs` and
  `generator/wall_tests.rs` green.

Done looks like: a test on the drawn frame that a heart has two lobes and one point; the golden
`tests/golden/looks.main.png` drawn again and looked at; the preview looked at and committed.

## Docs & ADRs to update

- docs/images/looks/hearts.png and its copy under site/images/looks/; CHANGELOG.md.
- docs/design/looks.md and docs/terms.json: the words are still true ("Soft hearts drifting up the wall, beating together").
- ADR: none expected.

Note (2026-12-22, crew5): Written 2026-12-22, not built or run: see docs/plans/untested/looks-drawn-ones-rebuilt.md

Note (2026-12-22, crew5): Parked 22 Dec after three readings: Anniversary redrawn reads safe in its first seconds, but minutes in, at speed 10 with a white tint, a place on a 4:1 surface that spans two or three lanes can brighten four times in a second, and so can a pixel with music jumping every picture (a copy, not a run). A builder writes the two failing tests named under Last reading in docs/plans/untested/looks-drawn-ones-rebuilt.md first, and counts half an hour of show time.
