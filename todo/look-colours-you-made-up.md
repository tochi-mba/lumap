---
id: look-colours-you-made-up
title: New look: Colours you made up, a grey picture turns to full colour that is not there
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: Stare at a dot for twenty seconds, and a black and white picture turns to full colour that
is not there.

The moment: Everyone says "it's in colour", then someone moves their eyes and it drains to grey.

How it works: A picture is shown for 20 seconds in strong opposite colours at even brightness,
with a dot to stare at. Then, in one cut, the same picture in greys. Tired eyes supply the true
colours for several seconds. Everyone in the room gets it at the same time, wherever they sit. Ten
seconds of rest, then the next of four pictures. It needs no music, and ignores it.

Settings: staring time (12 to 30 s, default 20, the dial); colour strength (through the tint,
default full).

Built from: four pictures drawn from simple shapes (balloons, poppies, beach huts, fruit) split
into brightness and colour, the cross of `LilacChaser` in `generator/illusions.rs` for the dot.

Hard part: the two pictures must have their outlines in exactly the same place, and nearly even
brightness in the first. The projector's own colours decide how well it works, so tune the
strength on the wall. The blurb must tell people to stare. The cut is meant to be a jump, so
`no_look_jumps_where_its_loop_comes_round` has to skip this one, as it skips the strobe.

Done when: a test shows the grey picture has no colour at all, red, green and blue equal at every
pixel; three people who have not seen it say what colour the poppies are.

Cost: light. Two still pictures; a new frame only at a change.

Size: small. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `LilacChaser` and `stamp` are in generator/illusions.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a picture (balloons, poppies, beach huts or fruit) in strong, wrong colours at even brightness, with a small dot in the middle and the words "Look at the dot" under it. After 20 seconds, in one cut, the same picture in greys, which the eyes fill with true colour for a few seconds. Then ten seconds of dark, and the next picture.
**Starts and ends:** it starts with the first coloured picture. A round is about 35 s; after the four pictures it begins again. It has a beginning, so joining in the middle of a staring time is poor: start it with `Start again` or a cue.
**Music and people:** none, on purpose. Music and people are ignored, and `Move with the music` is off and hidden or greyed with "This look keeps its own time".

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Colours you made up". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the coloured picture with the dot; the words are too small for a tile and are left off there. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Stare at the dot. Then a grey picture turns to colour that is not there. For a plain pale wall." The dial's label in the look's settings: "Staring time (12 to 30 s)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: people do not know they must stare, so the words "Look at the dot" are part of the picture on the wall, at a size read from the sofa. On a dark or coloured wall it works badly: the blurb says a plain pale wall.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The one cut from colour to grey is a single change every 30 s or so, far under three a second; the grey picture is not full white (hold it under about 80 %); the dark rest is a fade. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and finds `Move with the music` absent or greyed with its reason; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Colours you made up".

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

Note (2026-12-22, worktree-agent-a6f89b43ff56b9527): Written 2026-12-22, not built or run: see docs/plans/untested/look-colours-you-made-up.md
