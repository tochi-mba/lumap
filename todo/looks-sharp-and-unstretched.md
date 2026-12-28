---
id: looks-sharp-and-unstretched
title: Looks are drawn at twice the pixels where the frame allows, and more of them glow
status: open
priority: 1
area: looks
files: [crates/lumap-sources/src/generator/mod.rs, crates/lumap-sources/src/generator/glow.rs, crates/lumap-sources/src/generator/fitted.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5). Two parts are written and wait for the proving lane
(`docs/plans/untested/looks-sharp-and-unstretched.md`): a tall scene is fitted to its place in
`generator/fitted.rs` (cut when the shapes are within 1.35, else whole with soft mirrored sides),
and `generator/glow.rs` is the shared glow at quarter size, used by three looks. What is left:

**1. Sharper.** A look that takes the shape of its place is drawn with as many pixels as a
256 square (`GENERATOR_SIZE`, 341x192 on a 16:9 wall) and enlarged 5.6 times on a full HD wall.
Drawing at 512 is four times the pixels and about four times the time. The lead decided on
2026-12-22 (audit C17): only if the measured cost fits the 8 ms frame; if not, the graphics card
does it (`looks-drawn-by-the-graphics-card`), not the processor. So measure first: the ignored
test `generator_costs` in release, at 256 and at 512, for every kind, the table in the hand-back.
The slowest may stay at 256 or go to 384. `GENERATOR_SIZE` is also how `size_for` and
`fitted::scene` tell a tall scene from the rest, and many tests say 256: keep the two apart. The
Library's tiles (`preview_size` in `content_previews.rs`) must stay small and cheap.

**2. The glow for more looks.** `glow::glows` names three: Edge chase, Laser lissajous, Hearth
embers. The audit asked for every look. The others were left because a test in
`generator/wall_tests.rs` or beside the look holds them to black gaps or a clean rim (Neon outline,
Night windows, Starfield, Hearts, the pulsing grid, Radar, the moon, the compass, Frost crystal,
Sky lanterns), because they can flash (`flashes_per_second`), or because they have a glow of their
own (Candle, CRT phosphor, Hearts, Sky lanterns, Frost crystal). Taking a look's own glow out and
giving it the shared one is a change of its picture: one look at a time, looked at on a sheet
(`render_look_previews`).

**3. An Automatic choice in Fit.** A choice made for the surface is kept (the lead, 2026-12-22):
*Fill* cuts the scene, *Whole picture* shows all of it with soft sides, *Stretch* pulls it, and only
without a choice does the scene fit itself (`chosen_fit` in `crates/lumap-sources/src/shape.rs`).
What is missing is on the screen: *Picture shape* shows *Stretch* as picked when nobody has picked
anything (`Fit::chosen` is false), and once a person has pressed one of the three, only Undo takes
the surface back. Add *Automatic* as the first choice
(`crates/lumap-app/src/editor/panels/steps/media_fit.rs`), picked while `chosen` is false; it puts
back `Fit::for_content`. The numbers of `/surface/<id>/fit` stay 0, 1 and 2.

**Must stay true.** `no_generator_flashes_more_than_three_times_a_second_at_any_speed`,
`no_generator_costs_many_times_what_the_others_do`, the wall tests, no large area at full white,
names and OSC addresses as they are. An old show opens with the same look on the same surface.

**Done looks like.** A test that a look on a 1920x1080 surface is drawn at 512 or more on its long
side (or a note that the graphics card does it), the cost table, *Automatic* in Picture shape
with a test that presses it, and a sheet looked at for each look that gains the glow.

## Docs & ADRs to update

docs/design/looks.md, then cargo xtask docs; CHANGELOG.md; docs/images/looks when a picture changes.

Note (2026-12-22, worktree-agent-a4cefbb0a50bdcfba): Written 2026-12-22, not built or run: see docs/plans/untested/looks-sharp-and-unstretched.md
