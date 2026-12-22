---
id: look-a-cloud-of-its-own
title: New look: A cloud of its own, one small cloud having a bad day in a picture frame
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
**What is left (2026-12-22).** The storm, which is the default mood, is written: the whole round
of rain, wisp, sun, rainbow and growing back, as `GeneratorKind::CloudOfItsOwn`. Still to do, in
this order:

1. Prove it: the commands, the renders and the frame time in
   docs/plans/untested/look-a-cloud-of-its-own.md.
2. The mood dial (drizzle, storm, snow). It needs an arm in
   `library::render_dialled` (crates/lumap-sources/src/generator/library/mod.rs), a `Dial` in
   crates/lumap-core/src/project/generators.rs (default the storm) and its place in the pinned
   list in crates/lumap-core/src/project/dial_tests.rs. `look_dial`
   (crates/lumap-app/src/editor/panels/source_settings.rs) only draws a number slider: a mood
   with a name needs a choice there, or the words in the label. Snow must be fat flakes and
   pass the same brightness test as the rain.
3. Follow the weather widget, with its two lines in the settings. A look is told nothing about
   the show's other sources today, so typed words have to be handed to it from `SourceSet`.
4. The docs, the changelog and the words "fifty-nine".

The lightning is not on a beat, on purpose: held to a song, a fast one ran the look faster than is
safe to show. It is a slow swell once in 12 seconds, stronger while the music is loud, and it adds
under a tenth of full light, not the quarter named below.

What follows is the task as it was first written; `configure_project` below is the widget
source's own way in, not one a look has.

Pitch: One small cloud lives in the picture frame, and it is having a bad day.

The moment: It rains itself smaller and smaller until it is a wisp, the sun comes out, and it
looks pleased.

How it works: A puffy cloud drifts under the frame's top edge and rains. Water rises along the
real bottom edge and drains away at a corner, and a paper boat floats on it. Lightning glows
inside the cloud, softly, on a beat. As it rains it shrinks, then a short rainbow, then it grows
back. On a shelf the cloud wanders the length; on a round lamp it stays and drips. If the show has
a *Weather forecast* widget with words typed in it, the cloud does the same: snow, fog or a clear
sky.

Settings: mood (drizzle, storm, snow, follow the weather widget; default storm, the dial); speed
(0.5 to 2, default 1); tint (default cool white); Move with the music (on).

Built from: a baked puff moved about, streaks by `Canvas::around`, `configure_project` to read the
widget's `text`, the rings in `nature.rs`.

Hard part: rain is thin lines. Use forty fat short streaks, not four hundred fine ones. A fetched
forecast lives inside the widget and not in the project, so start with typed weather and say so.

Done when: a test shows the water never passes a fifth of the height and the lightning never beats
faster than three a second; renders of the moods.

Cost: light. One puff, forty streaks, a strip of water.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `Canvas::around` is in generator/canvas.rs, the rings and `flicker` in generator/nature.rs, `configure_project` in crates/lumap-sources/src/lib.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** one puffy white-grey cloud a third of the surface wide, under the top edge, on black. Fat short streaks of rain fall from it; a strip of water rises along the bottom edge with a paper boat on it. The cloud shrinks to a wisp, a short rainbow shows, and it grows back.
**Starts and ends:** it fades in as a full cloud. One round (rain, wisp, rainbow, growing back) takes about three minutes at speed 1 and then begins again with no jump. Taken off the surface it fades as every look does.
**Music and people:** with music the lightning glows inside the cloud on a beat, softly, never more than one glow a second. It does not react to people.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "A cloud of its own". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the cloud and its rain fill the tile; no thin lines. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "One small cloud having a bad day. For a picture frame, a shelf or a round lamp." The dial's label in the look's settings: "Mood (drizzle, storm, snow, follow the weather widget)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: "Follow the weather widget" with no Weather forecast widget in the show, or one with nothing typed in it: the cloud keeps the storm and the settings say "No weather widget with words in it: showing a storm". A fetched forecast is not followed yet; say that under the choice ("Follows what you typed into the widget").
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Lightning is a glow inside the cloud that rises over 0.2 s and is held to a quarter of full light; the to-do's own test holds it under three a second. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and reads the words for a missing weather widget; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: A cloud of its own".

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

Note (2026-12-22, worktree-agent-a0ffbd8f8c5bfa7d1): Written 2026-12-22, not built or run: see docs/plans/untested/look-a-cloud-of-its-own.md
