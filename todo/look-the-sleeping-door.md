---
id: look-the-sleeping-door
title: New look: The sleeping door, two closed eyes and slow breathing
status: open
priority: 2
area: library
files: [crates/lumap-session/src/scan/data.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Build the door first. The whole-wall sleeper is the same animal at room size and can follow once
creatures have their groundwork.

Pitch: The door has two closed eyes and breathes slowly; play a song and it wakes up.

The moment: The music starts, one eye opens, then the other, and wherever you stand it is looking
at you.

How it works: The door is lit evenly to its edges. Two eyelids, a brow and a mouth are drawn in
shallow relief. Breathing is the shading swelling and sinking every five seconds.
`AudioPulse::bass` follows the last bar, so it opens the lids over a second or two with no memory
needed, and the beat nods the brows. When the song stops the lids sag shut. Eyes drawn looking
straight out seem to look at every viewer at once (`any-angle.md` 1.3). The shape picks the face:
tall gets two eyes at head height, wide gets eyes far apart and a wide snoring mouth, small gets
one big eye. In silence it sleeps, and half opens one eye every few minutes.

Settings: how lightly it sleeps (0 to 1, default 0.5, the dial); breathing speed (0.3 to 2,
default 1); tint (default warm wood); Move with the music (on).

Built from: the relief part, `Canvas::sq` and `cover` in `generator/canvas.rs`, `pulse.rs`,
`set_shown_aspect` for the face.

Hard part: it must be charming, not sinister. Round lids, slow lashes, no teeth, pupils that never
snap. Try three faces on the wall and keep one.

Done when: tests show lids shut in silence, open at full bass, and no step between frames; renders
at door, shelf and square shapes show the three faces.

Cost: light. The lit door and face are baked; only the lids, pupils and one shading level move.

Size: medium. Wow: 5.

"The Sleeper", the whole wall asleep, is its own to-do: look-the-sleeper.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `cover` and `sq` are in generator/canvas.rs; `AudioPulse::bass` in crates/lumap-sources/src/pulse.rs; `set_shown_aspect` in generator/mod.rs; the relief shading in crates/lumap-vision/src/room_fx/topography.rs. `any-angle.md` is .claude/skills/lumap-show/references/any-angle.md. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** the door lit evenly in warm wood, with two closed eyelids, a brow and a mouth in shallow relief. The shading swells and sinks every five seconds: it breathes. Music opens one eye, then the other, and wherever you stand it looks at you. Tall shapes get two eyes at head height, wide ones eyes far apart and a snoring mouth, small ones one big eye.
**Starts and ends:** it fades in asleep. With no music it sleeps for ever and half opens one eye every few minutes. No end.
**Music and people:** music wakes it: the bass of the last bar opens the lids over a second or two, the beat nods the brows; when the song stops the lids sag shut. People: the door look does not use the camera (the stare works from every seat by itself).

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The sleeping door". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: two closed lids and a brow on a lit door, clearly asleep, not a blank. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A door with two closed eyes that breathes slowly. Play a song and it wakes up. For a door, a shelf back or a panel." The dial's label in the look's settings: "How lightly it sleeps". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: it must be charming, not sinister: round lids, no teeth, pupils that never snap (the to-do's own rule). A face on a bedroom door that opens an eye at night can frighten: with `Move with the music` off it never wakes, and the hint says so ("Off: it only sleeps").
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The door is lit evenly at eye height, so hold it warm and well under full white; breathing is a slow change of shading and the lids move over a second or more, so nothing flashes. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The sleeping door".

**Split when taken:** 1. One face on a door, tried on the wall in three drawings and one kept. 2. The three shapes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-the-sleeping-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-17.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-a4f5e0723dffbd3e3): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-sleeping-door.md
