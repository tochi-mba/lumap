---
id: tool-the-paper-test
title: Set-up tool: The Paper Test, a sheet of paper sets the wall's colour
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/output.rs, crates/lumap-session/src/state/editor_ops.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

Kind: tool. Goes on: one surface, then saved for the whole projector.

Pitch: Hold a sheet of white paper in the marked box and pick "one or two", like at the optician,
until the paper disappears into the wall.

The moment: The sheet in your hand vanishes.

How it works: The box is lit plain white, and paper is the same white in every house. The wall
round it is lit with a correction, one guess on the left half and another on the right. You press
the side that hides the paper better. Each answer halves what is left to try in brightness, warm
to cool, and green to pink; about nine presses end it. What remains is exactly the light that
makes your beige or grey wall look white, so films and pictures keep their colours. No camera is
used, on purpose: phones correct colour by themselves and cannot be trusted with this.

Settings: `Where` (which surface, default the one selected); `Keep brightness` (on/off, default
on: never lowers the light under 60 %).

Built from: `ColorAdjust::gain` in `crates/lumap-core/src/project/output.rs`; stands beside
`measure_output_color_gain` in `crates/lumap-session/src/state/editor_ops.rs`, and shows how far
the two agree.

Hard part: Paper held off the wall casts a shadow and gives itself away by its edge. Ask for it
flat on the wall with two bits of tape, and draw a soft 10 px dark line round the box so the real
edge is hidden.

Done when: a made-up viewer who always answers truly is led to within 3 % of the right gain on ten
wall colours; on the rig, a photo where the paper has to be pointed out.

Size: small. Wow: 4.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. `ColorAdjust` is in crates/lumap-core/src/project/output.rs; `measure_output_color_gain` is in crates/lumap-session/src/state/editor_ops.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **The paper test** with the picture: a hand holding a sheet of paper that is half vanished into the wall. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person stands at the wall holding
  paper, so the two answers must be on the phone remote and on a controller (left and right
  buttons) as well as the Left and Right arrow keys.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- On the wall, large: "Tape a sheet of white paper flat in the box." Then, each round: "Which
  side hides the paper better?" with **Left** and **Right** under the two halves, and a third
  answer, **Same**. Progress in words: "3 of about 9".
- The last answer can be taken back (**Back one**), since a wrong press is the likely mistake.
- At the end: "The paper is gone. Films and pictures now keep their colours on this wall."
  with **Keep it** and **Put it back as it was**. *Keep it* writes the projector's colour
  correction (`ColorAdjust::gain`): one undo step, named "Wall colour". Nothing is saved before
  that.
- *Keep brightness* on means the result never takes the light under 60 %; when the wall is too
  dark or too coloured for that, say so: "This wall is strongly coloured. It can be made white
  only by losing half the light. Keep the light, or keep the white?"
- The card shows how far this agrees with the camera's measurement
  (`measure_output_color_gain`) in words: "The camera says nearly the same" or "The camera
  disagrees: trust your eyes".
- This test needs colour vision. Say so before it starts: "If colours are hard for you to tell
  apart, ask somebody else to answer, or use Measure with the camera."
- Safety: the lit box is the size of a sheet of paper, not the wall; nothing flashes; the
  halves change only on a press.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-the-paper-test.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
