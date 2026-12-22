---
id: look-rollercoaster
title: New look: Rollercoaster, a little train rides the frame
status: open
priority: 3
area: library
files: [crates/lumap-core/src/autoshow/looks.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A little train climbs one side of the frame, hangs at the top corner, and drops down the
other.

The moment: The arms go up at the top. One hat comes off, floats down, and is caught on the next
lap.

How it works: The surface's own edge is the track. A chain pulls five cars slowly up the left,
they creep along the top, then fall down the right and race along the bottom until they brake. The
speed is worked out from height, so the fall feels like a fall. Wide shapes give a long race, tall
ones a long climb. With music the lap is a whole number of beats and the drop lands on one;
without it a lap takes 12 seconds.

Settings: cars (1 to 8, default 5, the dial); speed (0.5 to 2, default 1); track tint (default
warm bulbs); Move with the music (off).

Built from: the way `EdgeChase` measures round the border in `generator/looks.rs`; a table of
where the train is at each moment, worked out once per shape; the sum in `Ink::speed_at`
(`crates/lumap-core/src/autoshow/looks.rs`) to fit a lap to a song.

Hard part: corners. Round them, and turn each car by itself so the train bends. Cars must be about
5 % of the short side to survive a soft picture.

Done when: a test shows the train is fastest at the bottom right, never goes backwards and closes
its loop with no jump; a render shows it hanging at the top corner.

Cost: light. A thin band and five small shapes.

Size: medium. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `EdgeChase` measures round the border in generator/looks.rs; `Ink::speed_at` is in crates/lumap-core/src/autoshow/looks.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a thin track of warm bulbs round the surface's own edge. Five small cars are pulled slowly up the left side, creep along the top, hang a moment at the corner, then fall down the right and race along the bottom until they brake. Arms go up at the top; now and then a hat comes off and is caught next lap.
**Starts and ends:** it starts at the bottom of the climb. A lap takes 12 seconds without music and closes with no jump. No end.
**Music and people:** off by default. Switched on, a lap is a whole number of beats and the drop lands on one. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Rollercoaster". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the train hanging at the top corner. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A little train climbs one side of the frame and drops down the other. For a door frame, a picture frame or a window." The dial's label in the look's settings: "Cars (1 to 8)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: a surface with a very rounded or odd outline: the track follows the surface's four sides, and the blurb names frames. Cars under about 5 % of the short side vanish in a soft picture: with 8 cars on a small surface the dial's hint says "Fewer cars show better on a small frame".
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** A moving train of small lights; the bulbs do not chase or blink (they are steady), so nothing flashes. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Rollercoaster".

## Docs & ADRs to update

- User documentation pages:
  - `docs/perform/show-maker.md` -- automatic show planning, song structure, and transitions.
  - `docs/perform/cues.md` -- Perform Storyboard / Cue list workflow and transitions.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a90ecb334982652d7): Written 2026-12-22, not built or run: see docs/plans/untested/look-rollercoaster.md
