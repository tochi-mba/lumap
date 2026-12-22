---
id: look-flame-organ
title: New look: Flame organ, a row of flames along the shelf that plays the music
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
What is left (2026-12-22): the row itself is written, not built or run (docs/plans/untested/look-flame-organ.md): `FlameOrgan`, pilot lights, and each flame licking up by itself now and then. It is deaf on purpose. Still to do:

1. The music. `GeneratorSource` (crates/lumap-sources/src/generator/mod.rs) takes no bands. It has to keep smoothed ones and hand them to the drawing (through `Tuning` in generator/helpers.rs); `flames` in generator/library/flame_organ.rs already draws one height for each flame. A fall held to a fifth of a second is not enough by itself: a flame that rises at once and falls in 0.2 s can still go up and down more than three times a second. A flame that has begun to sink must also not rise again until a third of a second after its last rise. The row by itself already brightens a place up to twice a second at speed 10, so the music may add at most one. This is the dangerous kind (the flash limit): build, test and review it before it lands, with a drum roll and with short sounds that have silence between them.
2. Then set `audio_reactive: true`, change the blurb to the one under "Words", and add "Flame organ" to the list in `the_party_looks_place_generators_that_move_with_the_music`.
3. The dial, 5 to 24 flames: `dial` in crates/lumap-core/src/project/generators.rs, an arm in `render_dialled` in generator/library/mod.rs, and the list in crates/lumap-core/src/project/dial_tests.rs. Today the shape of the surface decides: 16 on a shelf, 8 on a square, 5 on a tall one. It must be safe to drag: if a new count moves the flames, a drag from end to end sweeps them past one place many times in a second. Fixed places that light one by one in a set order, each once in a drag, would not. The dial at its default has to draw what the look draws unset, on a tall surface too. Test a one-second drag, counting rises.
4. The docs, the frame time and the renders named below.

The whole of it, as it was asked for:

Pitch: A row of real-looking flames along the shelf jumps to the music, one flame for each note
range.

The moment: The bass drops and the left end of the shelf goes up like a blowtorch.

How it works: Sixteen flames stand on the surface's bottom edge, low notes on the left, high on
the right. Each flame's height is its band's loudness, blue at the root and yellow at the tip,
with a little lag and lean so it burns instead of bouncing. Between loud bars they sink to blue
pilot lights. A tall surface gets five big flames. Music from other apps gives only a level, not
bands; then the row shows a travelling wave that grows with the level. With no music, pilot
lights, and one flame now and then licking up as if it is bored.

Settings: flames (5 to 24, default 16, the dial); tint (default fire); flicker (through speed, 0.5
to 2, default 1); Move with the music (on).

Built from: `bands.rs` and `FrameSource::set_audio_bands`, which only the Audio scope uses today;
the `Candle` flame and `blackbody` in `generator/nature.rs`.

Hard part: lag needs memory and looks are drawn from the moment alone. Let the source, not the
drawing, keep smoothed bands and pass them in, so the same bands still draw the same picture. Hold
each flame's fall to a fifth of a second so nothing flickers.

Done when: a test with one band loud lights one flame tall and leaves the rest low; a render of
the pilot lights is never all black.

Cost: light to medium. Only the boxes round the flames are worked out; a quiet shelf is nearly
free.

Size: small. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `set_audio_bands` is in crates/lumap-sources/src/bands.rs and content_thread.rs; `blackbody` and the `Candle` flame in generator/nature.rs. The to-do says music from other apps gives only a level: that may no longer be true, since crates/lumap-sources/src/audio/live_ear.rs gives 16 bands (see todo/hear-anything-the-computer-plays.md). Check, and drop the travelling-wave fallback if bands always come. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** sixteen flames standing on the surface's bottom edge, blue at the root and yellow at the tip, low notes on the left. Each flame's height is how loud its notes are. Between loud bars they sink to small blue pilot lights.
**Starts and ends:** it fades in as pilot lights and has no end. When the music stops the flames sink to pilots over a second.
**Music and people:** it is made for music: each flame follows its band, with a little lag so it burns and does not bounce. With no music, pilot lights and one flame now and then licking up. It does not react to people.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Flame organ". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: a row of flames of different heights; five are enough for a tile. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "A row of flames along the shelf that plays the music, low notes on the left. For a shelf or a mantelpiece." The dial's label in the look's settings: "Flames (5 to 24)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: no music playing: pilot lights, not a black surface (the to-do's own test). `Move with the music` switched off: the settings say "This look needs the music to do anything" and it shows the pilots.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** A flame may not fall faster than a fifth of a second (the to-do's own rule), which also keeps a drum roll from flashing; flames are yellow and blue, never full white, and only the boxes round them are lit. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Flame organ".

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

Note (2026-12-22, worktree-agent-aed2df4fc795545ff): Written 2026-12-22, not built or run: see docs/plans/untested/look-flame-organ.md
