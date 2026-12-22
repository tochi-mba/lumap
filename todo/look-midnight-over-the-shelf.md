---
id: look-midnight-over-the-shelf
title: New look: Midnight over the shelf, rockets that light the wall around them
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: Rockets go up from the top of the shelf and burst on the wall, and each one lights up the
wall around it.

The moment: It is five to twelve and you notice they are coming faster.

How it works: A spark climbs from the surface's bottom edge on a wobble, slows, and opens into one
of five shapes (ball, willow, ring, crackle, heart). Every burst throws a soft wash of its colour
over the wall that fades before the surface ends and dies away, as a real one lights a house. On
each hour it fires as many as the clock strikes. From eleven to midnight the gap between rockets
shortens every ten minutes, and at twelve there is a two minute finale. With music launches are
timed so the burst, not the launch, is on the beat. With none, one every eight seconds.

Settings: seconds between rockets (2 to 60, default 8, the dial); speed (0.5 to 1.5, default 1);
tint (default white, which keeps the mixed colours); Move with the music (on).

Built from: the hour part, sparks as in `hearth.rs`, `Canvas::around`, the beat count and beat
phase.

Hard part: a wall washing bright on every burst is a flash. Let the wash rise over 0.2 seconds,
hold it to a quarter of full light, and never start more than two a second.

Done when: with the clock held at 12:00 a test counts twelve launches, and never more than three
washes in any second, even in the finale; three renders of one burst.

Cost: light to medium. At most five bursts of eighty sparks at once.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `spark` is in generator/hearth.rs; `Canvas::around` in generator/canvas.rs; `knows_the_hour` in generators.rs gives the clock. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a spark climbs from the surface's bottom edge, slows and opens into a burst (ball, willow, ring, crackle or heart) of about eighty sparks. Each burst throws a soft wash of its colour on the wall round it that dies before the surface's edge.
**Starts and ends:** one rocket every eight seconds. On each hour as many as the clock strikes. From eleven to midnight they come faster every ten minutes, and at twelve there is a two-minute finale, after which it goes back to one every eight seconds.
**Music and people:** with music the launch is timed so the burst is on the beat. With none, the dial's seconds. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Midnight over the shelf". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: one burst with its wash, mid-bloom. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Rockets that go up from the shelf and light the wall around them. They know when it is midnight." The dial's label in the look's settings: "Seconds between rockets (2 to 60)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: the finale goes by the computer's clock: if that is wrong, so is midnight (say so in the guide). Somebody who wants the finale now uses `Start again`, which the settings name "Fire the finale now" only if that is what it does; otherwise leave the button out.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The to-do's own rules are the safety: a wash rises over 0.2 s, is held to a quarter of full light, and never more than two start in a second (the test allows no more than three washes in any second, the finale included). Sparks are small; the wall is never white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and with the clock held at 12:00 counts twelve launches through the real source; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Midnight over the shelf".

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

Note (2026-12-22, crew5): Written 2026-12-22, not built or run: see docs/plans/untested/look-midnight-over-the-shelf.md
