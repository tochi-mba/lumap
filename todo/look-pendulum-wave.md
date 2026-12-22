---
id: look-pendulum-wave
title: New look: Pendulum wave, twelve weights that fall out of step and back
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: Twelve weights hang from the top of the frame, swing out of step into snakes and double
spirals, and come back into one line.

The moment: Just when it is chaos, it all lines up.

How it works: Each weight hangs from the surface's real top edge on a string whose length sets its
swing. The lengths are the true ones: the longest makes 12 swings in half a minute and the
shortest 23, so they drift apart, make patterns and meet again every 30 seconds. Nothing is faked,
and a viewer who knows the experiment will see that. With music the meeting lands on a beat and
each weight rings brighter as it passes the middle. On a wide shelf there are three sets side by
side, each starting later.

Settings: weights (6 to 18, default 12, the dial); speed (0.3 to 2, default 1); tint (default
amber to blue down the set); Move with the music (off).

Built from: `stamp` in `illusions.rs` for the weights, `off_line` for the strings, the sum in
`Ink::speed_at` (`autoshow/looks.rs`) to fit a round to a song.

Hard part: strings are thin. Draw them faint and two pixels wide, and let the weights, at 5 % of
the width, carry the picture.

Done when: a test shows all weights in line at 0 and 30 seconds, and length growing with the
square of the swing time; renders at 0, 7.5 and 15 s.

Cost: light. Twelve discs and twelve lines.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `stamp` is in generator/illusions.rs, `off_line` in generator/canvas.rs, `Ink::speed_at` in crates/lumap-core/src/autoshow/looks.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** twelve round weights hanging on faint strings from the surface's top edge, amber to blue down the row, each about 5 % of the width. They swing out of step into snakes and double spirals and come back into one line every 30 seconds.
**Starts and ends:** it starts with all in line and swinging together. A round is 30 s and repeats exactly. It has a beginning (the line), so `Start again` is offered.
**Music and people:** off by default. Switched on, the meeting lands on a beat and each weight brightens as it passes the middle. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Pendulum wave". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the weights in a snake, mid-round. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Twelve weights that swing out of step into waves and line up again. The real experiment, for a frame or under a shelf." The dial's label in the look's settings: "Weights (6 to 18)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: little to go wrong. On a surface wider than it is tall the strings are short and the swing small: the to-do draws three sets side by side there.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Smooth swinging, no flashing; weights are coloured discs, never white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Pendulum wave".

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

Note (2026-12-22, worktree-agent-a3be78453e06245ac): Written 2026-12-22, not built or run: see docs/plans/untested/look-pendulum-wave.md
