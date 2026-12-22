---
id: look-koi-under-the-table
title: New look: Koi under the table, fish that turn at the table's real edges
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/generator/library/koi_under_the_table.rs, crates/lumap-sources/src/generator/library/mod.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The table top is a dark pond, and slow orange fish turn at its real edges.

The look itself is written (docs/plans/untested/look-koi-under-the-table.md): seven fish on loops
that stay inside the picture, orange and white patches that differ on each, a rise with a ring and
a roll over gold every eight seconds at speed 1, moonlight glints, the tile, its colour, speed and
blurb. It is not proved until that file's row in docs/plans/untested/README.md says so.

What is left, each small enough for a change of its own:

1. **The dial, "Fish (3 to 12)", default 7.** Add an arm in `render_dialled`
   (generator/library/mod.rs), an arm in `GeneratorKind::dial`, the name in `only_some_looks_have_a_dial_a_beginning_or_the_hour`
   (project/dial_tests.rs), and make `FISH` an argument of `pond` and `rising`. The UI test finds
   the dial by its label. The count of rises at speed 10 must hold with 12 fish, and a fish must
   come and go by a fade as the dial moves.
2. **Fish swim round a pin.** No picture source is told anything about the surface that shows it
   but its shape (`FrameSource::set_shown_aspect`), and one source can be on several surfaces, so
   `Surface::pins` do not reach the drawing. That needs a way in first, and a decision on which
   surface's pins count. Then: no part of any fish within a hand of a pin over ten minutes, and the
   hint under the dial, "Put a pin where a bowl stands and the fish swim round it".
3. **Late at night they slow and gather.** `GeneratorKind::knows_the_hour` and an arm in
   `render_told` (generator/library/mod.rs). Slow them by the shape of the hour, never by multiplying
   the time that has passed, or they jump.
4. **With music, a fish rises on a beat and rolls over gold; never more than one ring a second.**
   The look does not answer music today, and `Move with the music` is off. Do not do it with
   `GeneratorKind::cycle`: a song that starts then slides the whole pond by seconds of swimming
   inside one beat, which is a flash. The rise needs a clock of its own, eased, and the count of
   rises at speed 10 (the last test in the look's file) must still hold with it.

The tint scales the whole picture, as every look's must (`every_generator_is_deterministic_and_consistent`),
so "a tint for the glints alone" is not to be done.

To prove it: 600 frames at 960x540 in a release build (median, worst, first), 8 ms the target; a
minute with Wall Sim open and no `frame.slow` line that names it; `lumap render` at door, shelf and
square shapes, looked at; and a real table. Varnish throws the light on to the wall: the blurb says so.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a33482cd36d8531b9): Written 2026-12-22, not built or run: see docs/plans/untested/look-koi-under-the-table.md
