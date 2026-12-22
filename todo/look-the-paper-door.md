---
id: look-the-paper-door
title: The paper door: people walk behind it too, and one comes to listen
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
**What is left (2026-12-22).** The paper, its lattice and the cat are written
(crates/lumap-sources/src/generator/library/paper_door.rs), not built or run: see
docs/plans/untested/look-the-paper-door.md. Still to do, in this order:
1. The walking figures: somebody with a tray, a child with a balloon, side view, six joints, loose
   robes over the legs. `Cat` has what they need: feet that hang on the distance walked
   (`Cat::paw`), the shadow rule (`Cat::cast`) and tapering parts (`Bone`). Legs under a robe
   must not light a place more than twice a second at speed 10: the look is safe by how it is drawn
   and has no rate in `flashing.rs`. Keep it so: no more than two dark parts at one height, and
   what swings under a tenth of full light (`legs_dark`).
   The name's blurb then says people.
2. The one that comes to the paper in a quiet passage, and figures that sway to the music, with
   "Move with the music" on again. Today music changes nothing: the look is not given it. A
   picture knows only one moment's pulse, and that falls to nothing in the silence between two
   notes, so a tail that swung wider with it jumped, and lit the paper by it five times a second.
   A sway has to follow something that never jumps.
3. The dial, "How busy the house is" (default 0.4; at its low end only the cat and far figures).
   It needs an arm in `GeneratorKind::dial`, one in `render_dialled`
   (crates/lumap-sources/src/generator/library/mod.rs), the list in
   `only_some_looks_have_a_dial_a_beginning_or_the_hour`, and the UI test that finds the dial by
   its label.
4. A hand that slides along the top of a panel now and then.
5. Fading in as empty lit paper. A look has no clock that starts when it is put up, so today the
   paper is simply there, empty, and a cue's fade brings it up.
6. The pages, the counts, the glossary entry, the changelog line, the measured frame time, and
   renders looked at by a person (door, shelf and square). A card in `tryout/` for the real door.

The rest of this file is the look as it was first asked for.

Pitch: The door turns to lamplit paper, and people walk about behind it.

The moment: The music stops, and a shadow comes close, grows sharp and leans in to listen.

How it works: A warm paper grid is lit to the door's edges. Behind it silhouettes pass: somebody
with a tray, a child with a balloon, a cat that stops and looks at you. Real shadow rules sell it:
near the paper a figure is small and sharp, near the lamp it is large and soft. Now and then a
hand slides along the top of a panel. With music the figures sway, and one comes to the paper in a
quiet passage. With none, somebody passes every 20 to 40 seconds.

Settings: how busy the house is (0 to 1, default 0.4, the dial); lamp tint (default warm white);
speed (0.5 to 1.5, default 1); Move with the music (on).

Built from: `cover` for edges of any softness, `off_line` for limbs, a baked grid and paper grain.

Hard part: a walk that looks like a walk. Use a side view only, six joints, feet that never slide,
and loose robes that hide the legs. The cat is easier: build it first.

Done when: a test shows a planted foot moves less than a pixel until it lifts; renders show a near
figure sharp and a far one soft.

Cost: light. One baked sheet and one or two figures in their own boxes.

Size: medium. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `cover` and `off_line` are in generator/canvas.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** the door as warm lamplit paper in a dark wooden grid, lit to its edges. Behind it grey silhouettes pass: somebody with a tray, a child with a balloon, a cat that stops and looks. Near the paper a figure is small and sharp; near the lamp, large and soft.
**Starts and ends:** it fades in as empty lit paper and has no end. Somebody passes every 20 to 40 seconds.
**Music and people:** with music the figures sway, and in a quiet passage one comes close to the paper and leans in. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The paper door". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the paper grid with one sharp silhouette of the cat. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A door of lamplit paper with people walking behind it. For a door or a tall panel." The dial's label in the look's settings: "How busy the house is". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: a figure that comes close and leans in can unsettle somebody alone at night: at the dial's low end only the cat and far figures come. The paper is a large lit area: see safety.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The paper is a big lit surface at eye height, so hold it warm and well under full white; figures move slowly and nothing flashes. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The paper door".

**Split when taken:** 1. The paper, the grid and the cat. 2. The walking figures (feet that never slide). 3. The one that comes to listen.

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

Note (2026-12-22, worktree-agent-a44c8e2e21bcf6d1c): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-paper-door.md

Note (2026-12-22, crew5): Parked 22 Dec after four readings: at a fixed shape it reads safe, but a round's length depends on the picture's width, so reshaping a wide surface while it runs cuts the cat to another moment each frame (5 to 8 rises a second in a copy). A builder writes the failing test named under Last reading in docs/plans/untested/look-the-paper-door.md first, and runs it.
