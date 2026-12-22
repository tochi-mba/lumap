---
id: look-koi-under-the-table
title: New look: Koi under the table, fish that turn at the table's real edges
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---

Pitch: The table top is a dark pond, and slow orange fish turn at its real edges.

The moment: The song starts, and one comes up, breaks the surface with a ring, and rolls over
gold.

How it works: Five to nine koi swim long smooth curves that stay inside the surface. Each body is
eight points that follow the head a moment late, so it bends the way a fish does. Orange and white
patches differ on every one. Fish keep clear of any pin on the surface, so a pin called "bowl"
where the fruit bowl stands makes them swim round it. Rings spread when one rises: on a beat with
music, now and then without. Late at night they slow and gather.

Settings: fish (3 to 12, default 7, the dial); speed (0.3 to 2, default 0.8); tint of the water's
glints (default moonlight blue); Move with the music (on).

Built from: `Surface::pins`, `hash` for the patches, the rings in `nature.rs`, `Canvas::around`.

Hard part: many tables are varnished and throw the light on to the wall. The blurb says matte
tables, or put a cloth on. Keep black patches small: they show the table, not a black fish.

Done when: a test shows no part of any fish crosses the edge or comes within a hand of a pin over
ten minutes; a render is recognised as fish.

Cost: light. About seventy small discs and a few rings.

Size: medium. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `Surface::pins` are the surface's pins in crates/lumap-core/src/project/; `Canvas::around` in generator/canvas.rs; the rings in generator/nature.rs; `hash` in generator/mod.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** the table top dark, with five to nine slow orange-and-white fish swimming long curves that turn at the table's real edges. Each bends as it swims. Now and then one rises and a ring spreads.
**Starts and ends:** it fades in with the fish already swimming and has no end. Late at night they slow and gather.
**Music and people:** with music a fish rises on a beat and rolls over gold; never more than one ring a second. People: none. A pin on the surface (the fruit bowl) is swum round.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Koi under the table". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: two or three fish seen from above on dark water. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Slow orange fish in a dark pond that turn at the table's real edges. For a matte table top; put a cloth on a shiny one." The dial's label in the look's settings: "Fish (3 to 12)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: a varnished table throws the light on to the wall: the blurb says so. A surface with no pins: the fish simply use the whole top. The hint under the dial tells the trick: "Put a pin where a bowl stands and the fish swim round it".
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Dark water and small fish: little light, no flashing; rings spread smoothly. It lights a table from above, never faces. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Koi under the table".

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
