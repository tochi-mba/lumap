---
id: looks-use-timed-and-relief
title: The first growing look uses TimedLayer and the first embossed one uses relief
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/generator/helpers.rs]
depends: []
added: 2026-12-20
---
generator/helpers.rs has TimedLayer (a layer worked out once per size and only compared with the clock) and relief (a shallow height map lit softly from the upper left). No look uses them yet, so they carry a dead-code allow. Done when one look in production uses each and the allow is gone.

## Added 2026-12-22 (todo review: where it lives, UI/UX, done; read from the code, not run)

Where it lives. `TimedLayer` and `relief` are in
`crates/lumap-sources/src/generator/helpers.rs`, tested in `helpers_tests.rs`, timed by
`helpers::costs` (printed by the ignored test `generator_costs`). Several open to-dos want
exactly these: a growing look (`look-web-in-the-corner`, `look-written-in-the-steam`) and an
embossed one (`look-under-the-wallpaper`, the bricks in `looks-walls-doors-and-windows`).
This to-do is done by the first of those that lands, so do not build a look only for it:
close it in that change.

No UI of its own: nothing a person sees changes because of this to-do. What a person sees is
the look that uses the helper, and that look's to-do says where it is found and what it
costs.

Done looks like, as above: one look in production uses each helper, the dead-code allow on
them is gone, and `cargo xtask ci` passes without it.

## Docs & ADRs to update

- docs/design/library.md and docs/design/looks.md where a person would notice; CHANGELOG.md.

Note (2026-12-22, worktree-agent-a18b2e65f8c8244a5): Written 2026-12-22, not built or run: see docs/plans/untested/looks-use-timed-and-relief.md
