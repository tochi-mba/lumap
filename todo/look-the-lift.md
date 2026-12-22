---
id: look-the-lift
title: New look: The lift, a door that opens on somewhere else every time
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The door is a lift: light slides down the crack as the cabin passes, a needle swings over
the top, and the doors part on somewhere else every time.

The moment: Once in a while they open on somebody already standing there. He looks at you, presses
the button again, and the doors close.

How it works: Two brushed-metal halves meet at a thin crack. A half-moon dial of lamps fills the
top seventh. Every 30 to 60 seconds a line of light runs down the crack, the needle settles, and
the halves slide apart for 12 seconds on one of the existing tall scenes (underwater hall, paper
forest, rainy alley, space station), already drawn in a door's shape. About one stop in nine is
the stranger, a plain shape with a hat. With music the doors open on a beat; without it they keep
their own time. A wide surface gets a goods lift whose shutter rises.

Settings: seconds between stops (15 to 120, default 45, the dial); speed (0.5 to 2, default 1);
metal tint (default warm steel); Move with the music (off).

Built from: `render_sized` in `generator/mod.rs` for the floors, `scenes_odyssey.rs` and
`scenes.rs` for the pictures, `come_and_go` in `scenes.rs` for the fades.

Hard part: a deep picture behind the doors slides against the frame as people walk. Keep each stop
short and pull the doors shut before anyone studies it. The metal needs a broad matte sheen: a
sharp highlight is right from one seat only.

Done when: a test shows the halves meet with no gap when closed and every floor comes up within
one round; three renders show closed, half open and open.

Cost: light while closed. While open, the one scene behind plus a copy, so medium: draw that scene
at its own size, where its picture is already cached. Give each lift its own starting moment so
twenty never open together.

Size: medium. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `render_sized` is in generator/mod.rs; the tall scenes in generator/scenes.rs, scenes_odyssey.rs and generator/scenes/; `come_and_go` in generator/scenes.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** two brushed-metal halves meeting at a thin crack, with a half-moon dial of small lamps over the top. A line of light runs down the crack, the needle settles, and the halves slide apart for 12 seconds on another place each time (an underwater hall, a paper forest, a rainy alley, a space station). About one stop in nine, somebody in a hat is already standing there; the doors close again.
**Starts and ends:** it starts closed. A stop comes every 30 to 60 seconds: light down the crack, open for 12 s, shut. No end. Each lift has its own starting moment so several never open together.
**Music and people:** off by default. Switched on, the doors open on a beat. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The lift". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the halves a third open on a blue scene, the dial above. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A lift whose doors open on somewhere else every time. For a door or a tall panel; a wide one gets a goods lift." The dial's label in the look's settings: "Seconds between stops (15 to 120)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: the stranger can startle: he is a plain shape with a hat, stands still, and the blurb or the guide says he may come. From far to the side the scene behind slides against the frame: stops are short on purpose.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The line of light down the crack is thin and brief; the doors slide, nothing blinks; the metal has a broad matte sheen, no sharp highlight and no white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and every floor comes up within one round through the real source; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The lift".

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

Note (2026-12-22, worktree-agent-af241f5cefd7b1d75): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-lift.md

Note (2026-12-22, worktree-agent-af241f5cefd7b1d75): Left after that: the dial (a stop lasts 18 s, so its range must start at 30, not 15), doors opening on a beat, a starting moment for each lift (all surfaces with a look share one source), a tint for the metal alone, the UI test, the docs. Why is in the untested file.
