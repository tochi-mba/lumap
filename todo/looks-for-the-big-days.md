---
id: looks-for-the-big-days
title: A look for Halloween, eyes that open in the dark
status: open
priority: 2
area: looks
files: [crates/lumap-sources/src/generator/library/eyes_in_the_dark.rs, crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-22
---
From the Looks audit of 2026-12-22 (2 of 5). It asked for looks for the days people decorate
for. This task keeps the Halloween part; the others are tasks of their own: looks-christmas-three,
look-fireworks-on-the-bar, look-birthday-with-a-name, look-bookshelf-that-hides-a-room. The door
that opens onto somewhere else is look-the-lift, and a hand on the glass is look-hand-in-the-door.

What is wanted: eyes that open in the dark. No jump scare, and nothing in it flashes. Found in the
Design workspace, Library tab, "Looks", category "Seasonal", and by typing "halloween". One press
puts it on the chosen surface, Undo takes it off; during a show it is content like any look.

Not here: "Frost crystal", the look the Library offers for Christmas and winter, flashes with the music
(up to 15 rises a second over a sixty-fourth of the picture) and draws pure white lines with a white tint.
It is cured by looks-use-timed-and-relief.

Done looks like: a UI test in `crates/lumap-app/src/editor/ui_tests/looks_tests.rs` finds the tile
by a search for the day, clicks it and finds it on the surface; the flash and wall tests pass; the
cost is stated (8 ms a frame is the target; `generator_costs` in release); the sheet from
`render_look_previews` was looked at.

## Docs & ADRs to update

- `docs/design/looks.md` and the counts of looks there and in `site/index.html`, then `cargo xtask docs`.
- `docs/terms.json`, `CHANGELOG.md`, `docs/reference/whats-new/0-16.md` (under 0.16.1). ADR: none expected.

Note (2026-12-22, worktree-agent-aa074da3d26350dfe): Written 2026-12-22, not built or run: see docs/plans/untested/looks-for-the-big-days.md
