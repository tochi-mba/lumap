---
id: look-tree-that-knows-the-date
title: New look: The tree that knows the date, a year in a minute and then today
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A tree grows up the door, runs through a whole year in one minute, and stops at today.

The moment: It slows down, the leaves settle, and it looks exactly like the trees outside.

How it works: Trunk and branches rise from the real bottom edge and fork to fit the shape: tall
and narrow on a door, wide and low on a shelf back. Blossom, green, orange, bare, snow on the
twigs, then blossom again, each leaf with its own days for opening and falling. After the first
run it stays on today and lives there: a bud opens, a leaf lets go and lies along the bottom. With
music leaves shiver with the bass and a few let go on a beat. South of the equator the year is
turned half round, when the show knows its place.

Settings: day of the year (today, or held anywhere; default today, the dial); speed of the year
(0.5 to 4, default 1); light tint (default warm); Move with the music (on).

Built from: the hour part with `day_of_year` in `sun.rs`, `project.ambient.location`, a baked set
of branches, petals from `CherryDrift` in `seasonal.rs`, the restart part for the run through the
year.

Hard part: a bare tree in January must still be worth looking at. Frost glints on the twigs and
one robin do that. Branches thinner than two pixels of the drawing are left out, not drawn faint.

Done when: with the date held at 15 January, 20 April, 10 July and 25 October four renders are
told apart at a glance; the last day of December meets the first of January with no jump.

Cost: light to medium. Branches are baked; four hundred leaves of a few pixels each are drawn.

Size: medium. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `day_of_year` is in crates/lumap-core/src/sun.rs; `CherryDrift` is a `GeneratorKind` ("Cherry blossoms"); `knows_the_hour` and `has_beginning` are in generators.rs. `location` was not found by grep in crates/lumap-core/src/ambient/: find where the show keeps its place before relying on it. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a trunk and branches rising from the surface's real bottom edge, forked to fit the shape. It runs through a year in a minute (blossom, green, orange, bare, snow on the twigs) and stops at today, looking like the trees outside. Then it lives there: a bud opens, a leaf lets go and lies along the bottom.
**Starts and ends:** it has a beginning: the minute-long run through the year, from `Start again` or its cue. After that it stays on today with no end; at midnight it moves on a day with no jump.
**Music and people:** with music leaves shiver with the bass and a few let go on a beat. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The tree that knows the date". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the tree in today's season; in winter, frost on bare twigs and one robin, not a blank. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A tree that runs through a whole year in a minute and stops at today. For a door or the back of a shelf." The dial's label in the look's settings: "Day of the year (today, or held anywhere)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: the show does not know where it is: the year is the northern one and the settings say "Tell lumap where you are and the seasons will fit" with the way to that setting. The computer's date is wrong: nothing to do; the dial can hold any day.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Leaves and petals are small and drift; nothing flashes. Snow and blossom are pale, never full white over a large area. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and holds the dial at four dates and gets four renders told apart; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The tree that knows the date".

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit U14: Christmas is in five to-dos (christmas-in-the-room, looks-for-the-big-days, look-advent-door, look-tree-that-knows-the-date and a line of library-says-what-a-tile-needs-and-costs). Say here which surfaces this one owns; the tree is planned twice, as a room effect and as a look.

Note (2026-12-22, worktree-agent-aa0e3dba0d1d9f2ca): Written 2026-12-22, not built or run: see docs/plans/untested/look-tree-that-knows-the-date.md
