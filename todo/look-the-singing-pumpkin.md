---
id: look-the-singing-pumpkin
title: New look: The singing pumpkin, the round lamp sings along
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: The round lamp is a carved pumpkin, and it sings along.

The moment: It forgets the words, looks left and right, and hums.

How it works: A lit orange globe with ribs, and eyes, nose and mouth cut through to a candle
flickering inside. The mouth opens with the level of the sound and the eyebrows jump on the beat.
It closes its eyes on long loud passages. In silence it grins, and every half minute makes a face.
On a wide shelf there are three pumpkins of different sizes who take turns every four beats; on a
tall door they are stacked.

Settings: friendly to spooky (0 to 1, default 0.3, the dial); skin tint (default orange); flicker
speed (0.5 to 2, default 1); Move with the music (on).

Built from: `flicker` and `blackbody` in `nature.rs`, the relief part for the ribs, `env`,
`beat_hit` and the beat count.

Hard part: `env` is the whole song, not the voice, so the mouth flaps on drums. When bands are
known, follow the middle ones, where voices are; otherwise move the mouth half as much.

Done when: a test shows a shut mouth in silence and a wide one at full level; a render on a round
lamp is called a pumpkin by someone not told.

Cost: light. Skin and ribs are baked; only the face is drawn again.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `flicker` and `blackbody` are in generator/nature.rs; `AudioPulse` (`beat_hit`) in crates/lumap-sources/src/pulse.rs. `env` is `AudioPulse::env` in the same file. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** an orange globe with ribs, lit from inside, with eyes, nose and mouth cut through to a flickering candle. The mouth opens with the sound and the eyebrows jump on the beat. On a wide shelf three pumpkins take turns; on a tall door they are stacked.
**Starts and ends:** it fades in grinning and has no end. In silence it grins and every half minute makes a face.
**Music and people:** made for music: mouth with the level (the middle bands, where voices are, when bands are known), eyebrows on the beat, eyes closed in long loud passages. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "The singing pumpkin". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: one pumpkin face with its mouth open. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A carved pumpkin that sings along with the music. For a round lamp, a shelf or a door." The dial's label in the look's settings: "Friendly to spooky". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: the dial starts at friendly (0.3). At spooky it may frighten small children; the blurb and the dial's hint say "Friendly for small children". No music: it grins and pulls faces, never a dead face.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The candle inside flickers slowly (a candle's, under three changes a second) and the mouth moves with a level that is smoothed, so drums do not make it flash. Orange, never white. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: The singing pumpkin".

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

Note (2026-12-22, worktree-agent-a8ce6f07a0caf3acb): Written 2026-12-22, not built or run: see docs/plans/untested/look-the-singing-pumpkin.md

Note (2026-12-22, crew5): Parked 22 Dec after three readings: music and steady speeds read safe, but a clock that jumps by whole turns or turns from speed 10 to 6 inside a face can brighten a few edge pixels four times in a second (a copy, not a run; needs OSC or a controller, the slider stops at 4). A builder writes the two tests named under Third reading in docs/plans/untested/look-the-singing-pumpkin.md first; a mend tried only in a copy is there too.
