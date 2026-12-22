---
id: look-two-birds-on-a-wire
title: New look: Two birds on a wire, far apart at dusk and asleep on each other by midnight
status: open
priority: 3
area: library
files: [crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---
Pitch: A wire sags across the top of the panel with two small birds on it, far apart.

The moment: You look up half an hour later and they are sitting close, and one has fallen asleep
on the other.

How it works: The wire hangs between the surface's two top corners. The birds preen, look about
and look at each other. Over the set time one shuffles along, stops, and pretends to look at
something. At the end they touch, and the wire sags a little more in the middle. After that, one
fetches a twig. With music both bob, and the shyer one is always slightly late on the beat. With
none, only the evening passes.

Settings: how long it takes (2 to 120 minutes, default 30, the dial); tint (default warm
moonlight); speed of the small movements (0.5 to 2, default 1); Move with the music (on).

Built from: `off_line` for the wire, a bird of four soft shapes, the beat count, the restart part.

Hard part: everything is in the timing and the poses. Six poses for each bird, long pauses, and
never two things at once. Dark birds do not show on black: draw the lit rim and the pale breast,
not a silhouette.

Done when: a test shows the gap only ever closes until they touch, and both sets of feet stay on
the wire while it sags; renders at 0, 50 and 100 %.

Cost: light. One line and two birds.

Size: small. Wow: 5.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `off_line` is in generator/canvas.rs. `has_beginning` and `Start again` exist for looks with a start. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** a thin wire sagging between the surface's two top corners, and two small birds on it, far apart, drawn as a lit rim and a pale breast on black. They preen and look about. Over half an hour one shuffles along, stops, pretends to look at something. At the end they touch, the wire sags a little more, and one falls asleep on the other.
**Starts and ends:** it has a beginning (far apart) and an end (asleep together), the dial's time apart, default 30 minutes. After the end one fetches a twig and they stay together until `Start again` or the cue fires again.
**Music and people:** with music both bob, the shy one a little late. With none, only the evening passes. People: none.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Two birds on a wire". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the two birds a little apart on the wire: at 96 px they must still be birds, so the tile shows them larger than the look does. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "Two birds on a wire, far apart at dusk and asleep on each other later. Leave it on all evening. For the top of a panel or a window." The dial's label in the look's settings: "How long it takes (2 to 120 minutes)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`, and it has a beginning, so its settings show `Start again` (`/source/<id>/restart`).
- Mistakes: it is so slow that somebody may think nothing happens: the blurb says to leave it on. Put on a wall mid-evening it starts from far apart; a person who wants the end soon turns the dial down.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** Almost no light at all and nothing fast: no risk of flashing or glare. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Two birds on a wire".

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

Note (2026-12-22, worktree-agent-ae04709668999cad6): Written 2026-12-22, not built or run: see docs/plans/untested/look-two-birds-on-a-wire.md
