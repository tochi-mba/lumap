---
id: look-lava-lamp
title: New look: Lava lamp, the lamp or the whole door
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The lamp, or the whole door, is a lava lamp.

The moment: Two blobs stretch, touch and become one, and the room goes quiet watching it.

How it works: Seven soft blobs warm at the bottom, stretch, rise, cool and sink, joining and
parting on the way, with a pool below and a cap above. They glow hottest at the bottom and darken
as they climb. A tall shape gets slow columns; a round one gets two lazy blobs. With music the wax
swells with the bass and glows on the beat, never faster. With none it is what it always was.

Settings: how much wax (0 to 1, default 0.5, the dial); speed (0.2 to 2, default 0.6); wax tint
(default orange to pink); Move with the music (off).

Built from: `cover` in `canvas.rs` for the edge where blobs join, `blackbody` as the idea for hot
and cool.

Hard part: the water between the blobs is not black in a real lamp, and here it must be. Give each
blob a soft halo that dies inside the surface, so it reads as lit liquid without a lit rectangle.

Done when: a test shows the wax's total area stays within 10 % over ten minutes and never touches
the sides; renders on a round and a tall shape.

Cost: medium. Seven distances per pixel. If many are up, draw it at half size, since it has no
fine edges.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `cover` is in generator/canvas.rs (not in crates/lumap-core); `blackbody` in generator/nature.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** seven soft blobs of orange to pink on black. They warm at the bottom, stretch, rise, cool and sink, joining and parting. Each has a soft halo that ends inside the surface, so no lit rectangle shows.
**Starts and ends:** it fades in mid-flow and has no end and no loop to see: a blob takes about a minute to rise.
**Music and people:** off by default. Switched on, the wax swells with the bass and glows on the beat, never faster. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Lava lamp". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: two blobs about to join. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A lava lamp, as slow as the real thing. For a round lamp, a tall panel or a whole door." The dial's label in the look's settings: "How much wax". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: very little to go wrong. On a wide, low surface the blobs have no room to rise: the blurb names tall and round shapes.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Slow and soft: nothing flashes, and the brightest wax is orange, not white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Lava lamp".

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

Note (2026-12-22, worktree-agent-ae302d19518765e8d): Written 2026-12-22, not built or run: see docs/plans/untested/look-lava-lamp.md
