---
id: looks-illusions-worth-filming
title: Stepping feet amazes on a wall instead of being an eye test
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/illusions/stepping_feet.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5 for the illusions; this one scored 1). Split the same
day: this task keeps "Stepping feet" (`GeneratorKind::SteppingFeet`) only. The others are
`looks-lilac-chaser-rebuilt`, `looks-waterfall-drift-rebuilt`, `looks-cafe-wall-more-cells`,
`looks-barber-pole-a-pole`, `looks-infinite-shaft-has-depth` and `looks-spinning-column-has-depth`.

What is wanted: it amazes on a wall, so that somebody films it. The rebuild is written: the
stripes fade away and show that the two feet were always side by side, then come back and the
feet walk again. The name on the tile, the category, the settings and the OSC address stay, and
a show saved before opens with the same look, drawn the new way.

What is left:
- Build and run it: `docs/plans/untested/looks-illusions-worth-filming.md` has the commands.
- `render_look_previews` (`crates/lumap-sources/src/generator/looks.rs`), the sheet looked at and
  committed. Its three moments (0.7, 2.3 and 4.1 s) all have the stripes there.
- `generator_costs` in release before and after, both numbers in the hand-back.
- Look at how bright it is on the real rig: it is much dimmer than it was, so that the music can
  never make it flash. The untested file says by how much and what would let it be brighter.
- The words: the blurb in `crates/lumap-core/src/looks.rs`, `docs/terms.json`, `CHANGELOG.md`.

Done looks like: its tests and the shared ones green, the sheet looked at and committed.

## Docs & ADRs to update

- `docs/design/looks.md`, then `cargo xtask docs`; `docs/terms.json` with the blurb; `CHANGELOG.md`
  and `docs/reference/whats-new/0-16.md`, saying that old shows show the new one.

Note (2026-12-22, worktree-agent-adeca7e6361f4a0ec): Written 2026-12-22, not built or run: see docs/plans/untested/looks-illusions-worth-filming.md

Note (2026-12-22, crew5): Parked 22 Dec after an independent second reading: Stepping feet rebuilt re-rounds its stripe count from the shape on every picture and turns when a surface passes from tall to wide, so a surface reshaped while it shows flashes (a model, not a run); its standing stripes are more than five pairs at 0.139 of full light; at a steady shape it sits at three with no headroom; the orange counts as saturated red. A builder writes a_surface_reshaped_while_it_shows_does_not_flash and the_stripes_are_never_a_pattern_that_can_harm first, and sees them fail; the rest is under Second reading in docs/plans/untested/looks-illusions-worth-filming.md.
