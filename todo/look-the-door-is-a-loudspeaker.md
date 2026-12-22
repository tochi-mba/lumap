---
id: look-the-door-is-a-loudspeaker
title: New look: The door is a loudspeaker, its cones move with the bass
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The door turns into a stack of speakers, and the cones move with the bass.

The moment: Someone puts a hand flat on the door to feel it thump.

How it works: The shape picks the cabinet: three cones down a door, two side by side on a wide
front, one on a square. Nothing is lit but cones, rings and screws. A cone going in and out is
only its shading shifting, a small depth that holds from every seat. The big cone follows the bass
and the beat, small ones shiver with the level. Two paper ribbons tied to the grille blow out on
each thump. In silence the cones rest, one lamp glows, and every few minutes a cone gives one
small jump, as if somebody plugged something in.

Settings: how far the cones move (0 to 1, default 0.6, the dial); cone tint (default warm grey and
copper); speed of the ribbons (0.5 to 2, default 1); Move with the music (on).

Built from: `AudioPulse::bass` and `beat_hit`, `set_shown_aspect`, baked rings.

Hard part: the shading must move, not the brightness, or it is a flashing disc. The total light of
a cone stays the same through a thump.

Done when: a test shows a cone's mean light changes under 5 % between rest and full push while its
rings move; renders of the three cabinets.

Cost: light to medium. A distance and one table lookup inside the cones, about half the surface.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `AudioPulse` (`bass`, `beat_hit`) is in crates/lumap-sources/src/pulse.rs; `set_shown_aspect` in generator/mod.rs. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** black, with nothing lit but speaker cones, their rings and screws: three cones down a door, two side by side on a wide front, one on a square. The big cone pushes in and out with the bass, shown only by its shading shifting. Two paper ribbons on the grille blow out on each thump. One small lamp glows.
**Starts and ends:** it fades in at rest and has no end. In silence the cones rest and every few minutes one gives a small jump.
**Music and people:** made for music: the big cone follows the bass and the beat, the small ones shiver with the level. People: none, though somebody will put a hand on the door.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The door is a loudspeaker". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: one cone with its rings, pushed half out. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "The door turns into a stack of speakers and the cones move with the bass. For a door or a cupboard front." The dial's label in the look's settings: "How far the cones move". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: no music: it rests, with the lamp on, never black (so the person sees it is working). `Move with the music` off: the settings say "This look needs the music to move".
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The to-do's own test is the safety: a cone's mean light changes under 5 % between rest and full push, so a thump is movement, not a flash. Greys and copper, never white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The door is a loudspeaker".

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-look-the-door-is-a-loudspeaker.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.

Note (2026-12-22, worktree-agent-ad0b2618e105be4c2): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-door-is-a-loudspeaker.md
