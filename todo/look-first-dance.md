---
id: look-first-dance
title: New look: First dance, two pairs of glowing footprints find each other and waltz
status: open
priority: 3
area: library
files: [crates/lumap-session/src/pulse.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: Two pairs of glowing footprints find each other on the floor and waltz.

The moment: A few minutes in, a small set of paw prints runs straight through the middle of it.

How it works: One pair of prints starts at each end, gold and silver, stepping closer, then they
dance: a true box step turning slowly round the surface, each print glowing as a foot lands and
fading over four beats. On a wall or a door they dance straight up it and across, which is
funnier. With music each step lands on a beat, counted in threes or fours. With none they keep a
slow 90 steps a minute.

Settings: dance (waltz in three, slow dance in four, cha-cha; default waltz, the dial); speed
without music (0.5 to 2, default 1); tint of the first pair (default gold); Move with the music
(on).

Built from: the beat count, `Canvas::around` with one shoe shape, `BEAT_GAP_LEAST` in
`crates/lumap-session/src/pulse.rs` for how often steps can come.

Hard part: a song does not say whether it is in three. Let the user choose, and never guess. Songs
over 180 beats a minute are answered every other beat, so steps must come from the count, not from
a tempo.

Done when: a test shows left and right feet always take turns and no print leaves the surface; a
person can stand on the gold prints and dance it.

Cost: light. Never more than 24 prints.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `Canvas::around` is in generator/canvas.rs; `BEAT_GAP_LEAST` is in crates/lumap-session/src/pulse.rs and crates/lumap-session/src/room/signals.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** two pairs of glowing footprints, gold and silver, each print the size of a real shoe on a floor (about a twelfth of the surface's short side elsewhere). They step toward each other from the two ends, then turn slowly round the surface in a box step, each print bright as it lands and fading over four beats.
**Starts and ends:** the walk toward each other takes about fifteen seconds, then the dance goes on without end. Now and then small paw prints run through. It has a beginning (the meeting).
**Music and people:** with music each step lands on a beat, counted in threes or fours as the person chose; over 180 beats a minute, every other beat. With none, 90 steps a minute. It does not react to people, though a couple can stand on the prints.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "First dance". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: four prints, two gold and two silver, mid-step. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Two pairs of glowing footprints find each other and waltz. For a floor, or straight up a door." The dial's label in the look's settings: "Dance (waltz in three, slow dance in four, cha-cha)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: a waltz chosen for a song in four looks out of step: the hint under the dial says "Pick three for a waltz, four for most songs. lumap does not guess."
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Prints glow up and fade over beats; nothing blinks. Gold and silver, never full white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: First dance".

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-first-dance.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a37beca633a8e281b): Written 2026-12-22, not built or run: see docs/plans/untested/look-first-dance.md
