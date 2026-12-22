---
id: look-advent-door
title: New look: Advent door, twenty-four shutters and one more open every day
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/banner/layout.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The door has twenty-four little shutters, and one more is open every day of December.

The moment: Today's shutter is rattling, and something inside is trying to get out.

How it works: The shutters fit the shape: four across and six down on a door, eight by three on a
wide front. Each is numbered. Days gone by stand open with a small lit scene inside: a candle, a
robin, a train, a snow globe. Today's shakes and swings open with a spill of warm light shortly
after the look starts, and again each hour. Tomorrow's shows a crack of light. With music the open
scenes glow on the beat. Set another date and it counts the last twenty-four days to a birthday or
a wedding. Outside that time all the shutters are shut and one peeps.

Settings: the day it leads to (any date, as `text`; default 24 December); lamp warmth (0 to 1,
default 0.7, the dial); shutter tint (default painted red and green); Move with the music (off).

Built from: the hour part with `civil_from_unix_secs` in `sun.rs`, digits from the fonts in
`crates/lumap-sources/src/banner/layout.rs`, a grid of cells as `Windows` in `generator/looks.rs`
has.

Hard part: twenty-four small pictures is real work, and each is only about 45 pixels across. Draw
them as two-colour shapes, ship eight that repeat with changed colours, and add more.

Done when: with the date held at 1, 15 and 24 December a test counts 1, 15 and 24 open; every
number can be read from the sofa on a real door.

Cost: light. A baked sheet, rebuilt once a day, and one or two moving shutters.

Size: medium. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `civil_from_unix_secs` is in crates/lumap-core/src/sun.rs, the digits' layout in crates/lumap-sources/src/banner/layout.rs, the `Windows` grid in generator/looks.rs; `knows_the_hour` in generators.rs is how a look gets the clock. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** the whole door covered by 24 painted shutters in rows, each with a big number. Past days stand open on a small warm-lit scene. Today's shutter shakes and swings open with a spill of warm light. Tomorrow's shows a crack of light.
**Starts and ends:** today's shutter opens a few seconds after the look starts, and again on each hour. The look itself has no end; at midnight the next shutter becomes today's. Outside the 24 days all are shut and one peeps.
**Music and people:** with music the open scenes glow gently on the beat. It does not react to people.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Advent door". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: four or six shutters with big numbers, one open: the grid must still be seen as shutters. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Twenty-four shutters, and one more open every day. For a door or a wide cupboard front." The dial's label in the look's settings: "Lamp warmth". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: the day it leads to is typed as a date. A date that cannot be read: the field says "Type a date like 24 December" and the old date stays. A date already past this year counts to next year's and says so ("Counting to 24 December next year"). The computer's clock is wrong: nothing can be done; the guide says the look goes by the computer's date.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The spill of light is warm and rises over half a second; the shaking shutter moves, it does not blink. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and types a bad date and reads the message; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Advent door".

**Check before building:** numbers must be readable from the sofa on a real door (about 45 px each in the drawing): look at a render on the wall before drawing 24 scenes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-advent-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U14: Christmas is in five to-dos (christmas-in-the-room, looks-for-the-big-days, look-advent-door, look-tree-that-knows-the-date and a line of library-says-what-a-tile-needs-and-costs). Say here which surfaces this one owns; the tree is planned twice, as a room effect and as a look.

Note (2026-12-22, worktree-agent-a15aff12870a1902a): Written 2026-12-22, not built or run: see docs/plans/untested/look-advent-door.md
