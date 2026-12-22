---
id: look-theatre-curtain
title: New look: Theatre curtain, velvet that opens on whatever is beneath
status: open
priority: 2
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: Heavy red velvet hangs over the door, and somebody behind it is looking for the gap.

The moment: Press play and the curtain sweeps open on whatever you put beneath it. Stop, and it
falls shut.

How it works: Deep folds hang from the real top edge and end in gold fringe at the bottom. They
sway a little, and a bulge travels along as a hand feels its way. With music the two halves gather
to the sides and the middle is clear, so the look on the surface underneath shows through; with
nothing beneath there is a warm spotlight and a pair of shoes. When the song stops they close.
With no music at all it opens for a minute in every three.

Settings: how far it opens (0 to 100 %, default 80, the dial); velvet tint (default deep red);
sway speed (0.3 to 2, default 1); Move with the music (on).

Built from: the clear parts, `AudioPulse::bass` for the opening. It also gives every other look an
entrance, and `/source/<id>/dial` lets a cue pull it.

Hard part: dark red throws little light, and the folds vanish on dark furniture. Keep the fold
tops near full brightness and the valleys black, and lift the red towards white as `content.md`
advises. The look cannot tell whether anything is beneath it, so the spotlight is a choice at the
dial's far end.

Done when: a test shows alpha 0 in the opened middle and the look beneath unchanged there; renders
closed, opening and open at door and wall shapes.

Cost: light. The shade is worked out once per column, not per pixel.

Size: small. Wow: 4.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `AudioPulse::bass` is in crates/lumap-sources/src/pulse.rs; the dial is already `/source/<id>/dial` (crates/lumap-core/src/project/params.rs). `content.md` is .claude/skills/lumap-show/references/content.md. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** heavy red velvet in deep folds hanging from the surface's real top edge, with gold fringe at the bottom. It sways, and a bulge travels along as if a hand were looking for the gap. Open, the two halves are gathered at the sides and the middle is clear, so the look on the surface beneath shows through.
**Starts and ends:** it starts closed. With music it opens when the song starts and falls shut when it stops; with none it opens for a minute in every three. No end.
**Music and people:** the music opens it (the bass of the last bars), and it sways with it. People: none. A cue can pull it with the dial.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Theatre curtain". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the curtain half open, folds and fringe clear. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Red velvet that opens on whatever you put beneath it. Put it on top of another look." The dial's label in the look's settings: "How far it opens". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: it cannot tell whether anything is beneath it. With nothing beneath, the open middle is black, which looks broken: the dial's far end is "with a spotlight" (the to-do's choice) and the hint says "Nothing beneath? Turn this all the way for a spotlight". Put under another surface instead of over it, nothing shows: the blurb says "on top".
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Dark red with bright fold tops, never white; opening and closing take a second or more; nothing flashes. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label, and a test with a look beneath finds that look unchanged in the opened middle; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Theatre curtain".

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

Note (2026-12-22, worktree-agent-a397a69a76b282683): Written 2026-12-22, not built or run: see docs/plans/untested/look-theatre-curtain.md

Note (2026-12-22, worktree-agent-a397a69a76b282683): Left after that change: the music opening it (AudioPulse::bass jumps in one frame, so it needs an eased level that something remembers, or the curtain cuts and can flash), the dial 'How far it opens' (library::render_dialled), the spotlight and shoes at its far end, the tile shown half open (steps/content_previews.rs), frame time, docs.
