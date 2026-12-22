---
id: look-the-lit-fuse
title: New look: The lit fuse, it fizzes round the frame and ends in a bang or a flag
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A fuse fizzes all the way round the frame, and everyone watches to see what happens at the
end.

The moment: Sometimes a burst of sparks fills the door. Sometimes there is a small puff, and a
little flag drops down that says BANG.

How it works: A cord runs round the surface's edge. A spark eats along it, spitting embers,
leaving a dull red glow that cools behind. On the last side it slows down, stops, seems to go out,
and then goes. Three endings take turns: the burst, the flag, and the fuse running in to light a
candle in the middle. With music the sparks jump on each beat. In silence it just burns.

Settings: seconds to burn (10 to 600, default 45, the dial); spark tint (default orange white);
Move with the music (on).

Built from: the border measure of `EdgeChase`, `spark` in `hearth.rs`, `blackbody` and the candle
in `nature.rs`, the restart part.

Hard part: a look joins show time in the middle, so without a restart the fuse starts half burnt.
*Start again* and a cue address come with it, or it is not worth shipping. The burst swells over a
quarter of a second: never a flash.

Done when: a test shows the spark reaches the end exactly at the set time after a restart, and the
burst never brightens the whole picture in one step; renders of the three endings.

Cost: light. A band, forty sparks, and one burst a lap.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `EdgeChase`'s border measure is in generator/looks.rs, `spark` in generator/hearth.rs, `blackbody` and the candle in generator/nature.rs. `has_beginning` in generators.rs and `Start again` (`START_AGAIN` in crates/lumap-app/src/editor/panels/source_settings.rs) already exist, so the "restart part" is there to use. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a cord round the surface's edge. A small bright spark eats along it, spitting embers and leaving a dull red glow that cools. On the last side it slows, stops, seems to go out, and then goes: a burst of sparks filling the surface, or a small puff and a flag that says BANG, or the fuse running in to light a candle in the middle.
**Starts and ends:** it has a true beginning and end: from `Start again` (or the cue that starts it) the spark reaches the end exactly at the set time, default 45 s. After the ending it rests for a few seconds and lights itself again.
**Music and people:** with music the sparks jump on each beat. In silence it just burns. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The lit fuse". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the spark on the top edge with embers and the cooling glow behind it. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A fuse fizzes round the frame, and everyone waits to see how it ends. For a door or a picture frame." The dial's label in the look's settings: "Seconds to burn (10 to 600)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: put on a wall mid-show, it would start half burnt: it always starts from the beginning when it is put on a surface and when its cue fires. The hint beside `Start again` says "Lights the fuse from the start".
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The burst swells over a quarter of a second and is never a flash (the to-do's own rule and test: the picture never brightens in one step); the flag ending has no burst at all. Sparks are orange-white and small. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, presses `Start again` and finds the spark at the start; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The lit fuse".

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

Note (2026-12-22, worktree-agent-a58c7328fa52d4575): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-lit-fuse.md

Note (2026-12-22, worktree-agent-a58c7328fa52d4575): Not in that change: starting from the beginning by itself on a surface or a cue, and what else is under 'Left on the to-do' there.

Note (2026-12-22, second reading): STILL TO DO, and the main point of this task: the fuse does not start from the beginning when it is put on a surface or when its cue fires (`Look::apply` and the cues do not touch `restart_token`). Until it does, do not close this.
