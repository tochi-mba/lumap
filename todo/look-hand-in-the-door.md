---
id: look-hand-in-the-door
title: New look: Hand in the door, the door goes soft and something presses out
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/looks.rs, crates/lumap-core/src/project/generators.rs]
depends: []
added: 2026-12-15
---

One cloth, two sizes: a door first, then the whole wall, where it can answer a hand held still.

Pitch: The door goes soft like stretched cloth, and a hand presses out from the other side.

The moment: The fingertips show first, five small dents, then the whole palm, then it draws back
and the door is a door.

How it works: The door is lit evenly. A baked height map of a hand, one of three poses, rises
through the surface: what shows is the hand's height less the gap still left, so fingertips appear
before the palm as they would through cloth. Soft shading, a few centimetres of depth. Every half
minute it tries another place. *Who is there* can be set to cat's paws, which knead. With music a
press lands on the beat. With none it keeps its slow round.

Settings: who is there (hand, two hands, cat's paws; default hand, the dial); speed (0.5 to 1.5,
default 1); door tint (default neutral warm); Move with the music (off).

Built from: the relief part, a baked hand made of rounded capsules, `come_and_go` in `scenes.rs`.

Hard part: a bad hand looks like a glove. Build the height map from real proportions with soft
joins, at 160 pixels across, and look at it on the wall before anything else.

Done when: a test shows the door is perfectly even before and after a press; a strip of five
renders shows fingertips, then palm, then away.

Cost: medium while pressing, about a third of the surface shaded from the baked map. Light between
presses.

Size: medium. Wow: 5.

Also asked for as "Soft Wall" (creatures 3d), to fold in:

Pitch: Your wall turns to stretched cloth, and things press out of it from behind: a hand, a ball,
the beat.

The moment: You hold your hand up in the light and a hand presses out to meet it. Take yours away
and the dent sinks back slowly, like dough.

How it works: A height picture of the wall, never over 5 cm, shaded by the pinned lamp: bright on
slopes that face it, black on those that turn away, a short soft shadow beyond, and wrinkles that
run between two bumps near each other. Pushers are simple shapes: a ball, a palm with five
fingers, a shoulder, letters. Each lump brings its own pool, so the rest of the wall stays dark.
Real edges hold the cloth down like tacks, so it sags between the door frame and the shelf. Bass
pushes from the middle and treble drums with fingertips. A located controller makes a dent in the
wall around itself. With no people, hands wander and knock. With no scan the cloth is tacked at
the surface's edges. With no music it breathes.

Hard part: a camera on Wi-Fi lags, so an answering hand always comes late. Make late part of the
idea: it presses out a second after you hold still, and only where you have held still.

Walking away: 5 cm deep at most, so it holds to about 45 degrees.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**Where it lives:** a new `GeneratorKind` in crates/lumap-core/src/project/source_types.rs; its category, dial, `has_beginning` and `knows_the_hour` in crates/lumap-core/src/project/generators.rs (`GeneratorKind::ALL` is 63 long today); one `Look` in `LOOKS` in crates/lumap-core/src/looks.rs (name, colour, speed, blend, `audio_reactive`, blurb); the drawing in a new file under crates/lumap-sources/src/generator/. `come_and_go` is in generator/scenes.rs; the relief shading is in crates/lumap-vision/src/room_fx/topography.rs. The hand's height map is new. `the_docs_count_the_looks_right` pins 59 looks: change it together with README.md, docs/design/looks.md and site/index.html, which say the number.

**On the wall:** the door lit evenly in a warm neutral, like stretched cloth. Five small dents show first (fingertips), then the whole palm presses out a few centimetres, holds, and draws back until the door is flat again.
**Starts and ends:** a press takes about six seconds and comes every half minute, in another place each time. Between presses the door is simply lit. No end.
**Music and people:** with music a press lands on the beat (the palm's fullest moment), never more than one every few seconds. The door look does not react to people; the whole-wall version below answers a hand held still, a second late on purpose.

**UI/UX:**
- Where: Design workspace, Library tab, Looks filter. The tile is named "Hand in the door". Its picture is the look itself, drawn small and moving (`look_preview` in crates/lumap-app/src/editor/panels/steps/content_previews.rs), so it must read at 96 px: the palm pressed half out of an evenly lit door. A look that moves with the music gets the music badge by itself.
- Words: the blurb, one plain line: "The door goes soft like cloth and a hand presses out from the other side. For a door or a tall panel." The dial's label in the look's settings: "Who is there (hand, two hands, cat's paws)". Every other setting keeps the label the other looks use (`Move with the music`, speed, tint).
- Use: one press puts it on the chosen surface, as every look; one undo takes it away. Experts: the dial is `/source/<id>/dial`.
- Mistakes: this can frighten a small child or a guest who does not expect it: the blurb says what it does, and "cat's paws" is the gentle choice. On a door with deep panels the even light is broken; the blurb says a flat door.
- Live show: it is a source like any other, so nothing of the editor reaches the projector and Blackout covers it. Phone remote: nothing new; a cue that holds it fires from the phone like any cue.
- Every new control has a spoken name (`labelled_by`), is reached with Tab, and says its state in words, not by colour alone.

**Safety:** The door is lit evenly, so hold its level well under full white (it is a big area at eye height); the press is shading that moves, the total light hardly changes, so nothing flashes. The new kind must pass `no_generator_flashes_more_than_three_times_a_second_at_any_speed` (crates/lumap-sources/src/generator/flash_tests.rs) at every speed. No test for "never a full-white frame" was found by grep: add one assert for this look with `brightest` and `black_share` from generator/wall_tests.rs.

**Frame time:** 8 ms a frame is the target, and "Cost" above is a guess until measured. Measure in a release build: 600 frames at 960x540, the median, the worst and the first frame (baking) given apart in the pull request. Then a minute on a surface with Wall Sim open and no `frame.slow` line in the log that names it (`source1` to `source3`, docs/developers/logs.md). Over 8 ms: bake more or draw at half size before it is merged; three finished looks were held back for this (todo/looks-for-the-big-days.md, and todo/looks-drawn-by-the-graphics-card.md is the lasting fix).

**Done looks like, besides the tests above:** a UI test in crates/lumap-app/src/editor/ui_tests/looks_tests.rs opens the Library, finds the tile by its name, puts it on a surface and finds the dial by its label; `no_look_jumps_where_its_loop_comes_round` (generator/wall_tests.rs) passes, or names this look as an exception with the reason; renders through `lumap render` at door, shelf and square shapes were looked at; docs/design/looks.md has its line; CHANGELOG.md says "New look: Hand in the door".

**The folded "Soft Wall" part is bigger than the look itself.** It needs: a tile under Room FX or Creatures & 3D (not Looks) named "Soft Wall"; "Scan the room first" when there is no scan; with a camera, the words "Hold your hand still in the light" once on the wall; the camera's lateness said in the tile's hover text ("It answers a moment after you hold still"); the Hands switch of todo/hands-off-switch-while-live.md turning the answering off. Make it a to-do of its own when the door look is taken.

**Split when taken:** 1. The door look with one baked hand, looked at on the wall first (a bad hand looks like a glove). 2. Two hands and cat's paws. 3. Its own task with its own file: "Soft Wall", the whole wall with a scan, pushers, bass and treble, a located controller and the hand that answers a hand. That part is a room effect, needs a camera and a scan, and belongs with the Creatures & 3D tiles, not with the looks.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-look-hand-in-the-door.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
