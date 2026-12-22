---
id: tool-walk-the-edge
title: Set-up tool: Walk the Edge, press when the light falls off and the outline is exact, with no camera
status: open
priority: 2
area: library
files: [crates/lumap-core/src/inset.rs, crates/lumap-session/src/outline_surface.rs, crates/lumap-session/src/state/pads.rs, crates/lumap-app/src/editor/panels/steps/content.rs]
depends: []
added: 2026-12-15
---

The hand-made way to a perfect edge, for when there is no camera or the scan could not read an
object. Keep it in step with what the scan's own edge finding does.

Kind: tool. Goes on: one surface.

Pitch: A line of light walks out of your object a pixel at a time, and the instant it falls off
the edge on to the wall behind, you press the button and lumap trims the surface there.

The moment: The line drops off the rim of the bowl and reappears half a metre away.

How it works: The object is lit a calm blue. One side at a time, a bright amber line starts inside
and steps outward, 4 px a step and then 1 px. Anything standing in front of the wall makes the
line jump sideways when it passes the edge, so wasted light shows itself. Two presses (out, then
back in) are averaged, and that side moves in. When every side is done it flips to proof: object
white, everything outside it amber; any amber on the object or white on the wall is what is still
wrong. With a camera, the jump is found for you. No scan or camera needed: your eyes and one
button.

Settings: `Safety rim` (0 to 10 px kept dark, default 2); `Speed` (slow / normal, default normal);
`Who watches` (me / camera, default me).

Built from: `crates/lumap-core/src/inset.rs`, which already moves chosen sides inward; the step
finding in `crates/lumap-session/src/outline_surface.rs`; controller buttons through
`crates/lumap-session/src/state/pads.rs`.

Hard part: Standing right beside the projector you see no jump, because its eye and yours are in
the same place. The first screen says "stand a step to the side". Flat things, like a poster, have
no jump either: there the line just leaves the paper, so it changes colour each step to make that
easy to see.

Done when: in the synthetic room, the camera mode lands within 2 px of the box's true edge on each
side; by hand on the rig, a bowl is trimmed in under a minute and Check glare finds no stray
light.

Size: medium. Wow: 4.

Where it lives (checked 2026-12-22): a set-up tool today is a test pattern on the tool stage.
`ToolKind` in crates/lumap-session/src/state/tool_stage.rs has one variant, `Pattern`. The stage
shows a picture pixel for pixel on one projector, over the show, without touching the show or
its undo history. One click on a tile puts it up; a second click, Escape or *Take it off* takes
it down; a scan, a check or going live takes it down first; it comes down by itself after 20
minutes with nobody at the controls (`LEFT_ALONE`). The tiles are in Design, Library, *Set up*
(`Tile::Pattern` in crates/lumap-app/src/editor/panels/steps/content.rs). All of that is tested
in crates/lumap-app/src/editor/ui_tests/tool_tests.rs. This tool is a new `ToolKind`. What is new
is that it takes input while it is up, which a pattern does not: build that once, for all the
`tool-*` to-dos, in the first one taken. Sides are moved inward by crates/lumap-core/src/inset.rs.

UI/UX:
- Where: Design, Library, *Set up*, a tile named **Walk the edge** with the picture: a bowl with a line of light stepping off its rim. One
  click puts it up on the selected projector; a second click, Escape or *Take it off* takes it
  down. The words on the wall are part of the tool's picture, in letters readable from 3 m;
  nothing of the editor is ever drawn on the projector.
- While it is up, the editor shows a small card with the same words as the wall, the controls
  below and *Take it off*. Every control on it has an accessible name and can be reached and
  worked by keyboard.
- The person is often at the wall, not at the laptop: the person stands a step to the side
  of the projector with one button: Space, a controller button
  (crates/lumap-session/src/state/pads.rs) or one large button on the phone remote.
- It cannot start in a live show (the tile is greyed with "Stop the show first"), it comes off
  when a show goes live, and Blackout and the B key work over it.
- Guide: docs/rig/test-patterns.md is the nearest page; when there are three tools, give them a
  page of their own in docs/nav.json. CHANGELOG under Added.
- It goes on one surface: with none selected the tile says "Pick a surface first".
- On the wall and the card, first: "Stand one step to the side of the projector." Then, per
  side: "Press when the line falls off the edge." and "Now press when it climbs back on." Then
  the next side, named ("Left side, 2 of 4"). At the end, the proof view and: "White on the
  thing, stripes on the wall behind. See stripes on the thing? Do that side again."
- Keys: Space is the one button; Backspace does the last side again; Escape stops and keeps the
  sides already done.
- Each side moved is one undo step ("Trim left side"), so one wrong press costs one Undo, not
  the whole walk. The surface's content, masks and pins are kept.
- A press far too early or too late (the two presses disagree by more than 6 px): "Those two
  did not agree. Once more." Nothing is moved on a doubtful pair.
- The proof view must not depend on colour: outside is striped amber, the thing is plain white.
  While walking, the line changes shape as well as colour each step on flat things.
- **Who watches** (*me* / *camera*): with the camera, the same words but no pressing; if the
  camera cannot find the jump it says "I cannot see the jump. Press it yourself."
- Safety: a calm blue and a thin line, under full white, stepping at most 3 times a second.
- Keep it in step with the scan's own edge finding (crates/lumap-session/src/outline_surface.rs),
  as said above: one function that moves a side, used by both.

Done looks like, added: a UI test in tool_tests.rs puts it up from its tile by name, works it by
keyboard alone, reads the words on the card, and takes it off with Escape; the existing tests
that a scan, a controller search and going live take a tool off still pass with this tool up.
Drawing one frame at 1920x1080 takes under 8 ms, timed in a unit test and written in the change.

Size: medium. By hand (no camera) is one change; *camera* is a second. Say so when
taking it.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-tool-walk-the-edge.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
